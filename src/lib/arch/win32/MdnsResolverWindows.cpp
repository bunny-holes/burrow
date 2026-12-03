/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

// The multicast query API is declared only for Windows 10 targets.
#if !defined(_WIN32_WINNT) || _WIN32_WINNT < 0x0A00
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif

#include "arch/win32/MdnsResolverWindows.h"

#include <winsock2.h>
#include <ws2tcpip.h>

#include <windows.h>

#include <windns.h>

#include <chrono>
#include <condition_variable>
#include <cstring>
#include <map>
#include <memory>
#include <mutex>

namespace deskflow::arch::mdns {

namespace {

using StartQueryFn = DWORD(WINAPI *)(PMDNS_QUERY_REQUEST, PMDNS_QUERY_HANDLE);
using StopQueryFn = DWORD(WINAPI *)(PMDNS_QUERY_HANDLE);
using FreeFn = VOID(WINAPI *)(PVOID, DNS_FREE_TYPE);

constexpr auto kTimeout = std::chrono::milliseconds(1500);
constexpr auto kGracePeriod = std::chrono::milliseconds(100);

struct Api
{
  StartQueryFn start = nullptr;
  StopQueryFn stop = nullptr;
  FreeFn free = nullptr;

  bool available() const
  {
    return start && stop && free;
  }
};

const Api &api()
{
  static const Api loaded = [] {
    Api result;
    if (HMODULE dnsapi = LoadLibraryExW(L"dnsapi.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32)) {
      result.start = reinterpret_cast<StartQueryFn>(GetProcAddress(dnsapi, "DnsStartMulticastQuery"));
      result.stop = reinterpret_cast<StopQueryFn>(GetProcAddress(dnsapi, "DnsStopMulticastQuery"));
      result.free = reinterpret_cast<FreeFn>(GetProcAddress(dnsapi, "DnsFree"));
    }
    return result;
  }();
  return loaded;
}

//! What the callbacks of one lookup write into; it outlives the lookup while a callback holds it.
struct Lookup
{
  std::string name;
  std::mutex mutex;
  std::condition_variable answered;
  std::vector<Address> addresses;
  bool stopped = false;
};

// Callbacks run on thread-pool threads and can arrive after DnsStopMulticastQuery. Their context
// is a lookup id; a late callback finds no entry and only frees its records.
std::mutex g_lookupsMutex;
std::map<ULONG_PTR, std::shared_ptr<Lookup>> g_lookups;
ULONG_PTR g_nextLookupId = 1;

std::string toUtf8(PCWSTR text)
{
  if (!text)
    return {};
  const int size = WideCharToMultiByte(CP_UTF8, 0, text, -1, nullptr, 0, nullptr, nullptr);
  if (size <= 1)
    return {};
  std::string out(static_cast<size_t>(size - 1), '\0');
  WideCharToMultiByte(CP_UTF8, 0, text, -1, out.data(), size, nullptr, nullptr);
  return out;
}

std::wstring toWide(const std::string &text)
{
  const int size = MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1, nullptr, 0);
  if (size <= 1)
    return {};
  std::wstring out(static_cast<size_t>(size - 1), L'\0');
  MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1, out.data(), size);
  return out;
}

VOID WINAPI queryCallback(PVOID context, PMDNS_QUERY_HANDLE, PDNS_QUERY_RESULT result)
{
  if (!result)
    return;

  std::shared_ptr<Lookup> lookup;
  {
    std::scoped_lock lock{g_lookupsMutex};
    if (const auto it = g_lookups.find(reinterpret_cast<ULONG_PTR>(context)); it != g_lookups.end())
      lookup = it->second;
  }

  // The records belong to the callback, whether or not anyone still waits for them.
  const auto records = reinterpret_cast<PDNS_RECORDW>(result->pQueryRecords);
  if (lookup && result->QueryStatus == ERROR_SUCCESS) {
    std::scoped_lock lock{lookup->mutex};
    const auto before = lookup->addresses.size();
    for (auto record = records; record; record = record->pNext) {
      if (!sameName(toUtf8(record->pName), lookup->name))
        continue;
      if (record->wType == DNS_TYPE_A) {
        unsigned char octets[4];
        std::memcpy(octets, &record->Data.A.IpAddress, sizeof(octets));
        lookup->addresses.push_back(Address::fromIpv4(octets));
      } else if (record->wType == DNS_TYPE_AAAA) {
        unsigned char octets[16];
        std::memcpy(octets, &record->Data.AAAA.Ip6Address, sizeof(octets));
        lookup->addresses.push_back(Address::fromIpv6(octets));
      }
    }
    if (!lookup->stopped && lookup->addresses.size() != before)
      lookup->answered.notify_all();
  }
  if (records)
    api().free(records, DnsFreeRecordList);
}

} // namespace

std::vector<Address> resolveWithMulticastDns(const std::string &name)
{
  const auto &dns = api();
  if (!dns.available() || !isLocalName(name))
    return {};

  std::string queryName = name;
  if (!queryName.empty() && queryName.back() == '.')
    queryName.pop_back();
  const std::wstring wideName = toWide(queryName);
  if (wideName.empty())
    return {};

  auto lookup = std::make_shared<Lookup>();
  lookup->name = queryName;
  ULONG_PTR id = 0;
  {
    std::scoped_lock lock{g_lookupsMutex};
    id = g_nextLookupId++;
    g_lookups.emplace(id, lookup);
  }

  // One query per record type; each request and handle stays valid until its stop call returns.
  constexpr WORD types[] = {DNS_TYPE_A, DNS_TYPE_AAAA};
  MDNS_QUERY_REQUEST requests[2] = {};
  MDNS_QUERY_HANDLE handles[2] = {};
  bool started[2] = {false, false};
  for (int i = 0; i < 2; ++i) {
    requests[i].Version = DNS_QUERY_REQUEST_VERSION1;
    requests[i].Query = wideName.c_str();
    requests[i].QueryType = types[i];
    requests[i].QueryOptions = 0;
    requests[i].InterfaceIndex = 0;
    requests[i].pQueryCallback = &queryCallback;
    requests[i].pQueryContext = reinterpret_cast<PVOID>(id);
    const DWORD status = dns.start(&requests[i], &handles[i]);
    started[i] = status == ERROR_SUCCESS || status == DNS_REQUEST_PENDING;
  }

  std::vector<Address> addresses;
  if (started[0] || started[1]) {
    std::unique_lock lock{lookup->mutex};
    const auto deadline = std::chrono::steady_clock::now() + kTimeout;
    if (lookup->answered.wait_until(lock, deadline, [&] { return !lookup->addresses.empty(); })) {
      // Give the other record type a moment to arrive.
      const auto graceEnd = (std::min)(deadline, std::chrono::steady_clock::now() + kGracePeriod);
      lookup->answered.wait_until(lock, graceEnd, [] { return false; });
    }
    lookup->stopped = true;
    addresses = lookup->addresses;
  }

  for (int i = 0; i < 2; ++i) {
    if (started[i])
      dns.stop(&handles[i]);
  }
  {
    std::scoped_lock lock{g_lookupsMutex};
    g_lookups.erase(id);
  }

  return orderForConnect(addresses);
}

} // namespace deskflow::arch::mdns
