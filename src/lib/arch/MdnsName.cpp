/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "MdnsName.h"

#include <algorithm>
#include <cstdio>

namespace deskflow::arch::mdns {

namespace {

std::string_view withoutTrailingDot(std::string_view name)
{
  if (!name.empty() && name.back() == '.')
    name.remove_suffix(1);
  return name;
}

char lower(char c)
{
  return (c >= 'A' && c <= 'Z') ? static_cast<char>(c - 'A' + 'a') : c;
}

bool isLinkLocal(const Address &address)
{
  return address.ipv6 && address.bytes[0] == 0xfe && (address.bytes[1] & 0xc0) == 0x80;
}

} // namespace

Address Address::fromIpv4(const unsigned char (&octets)[4])
{
  Address address;
  std::copy(std::begin(octets), std::end(octets), address.bytes.begin());
  return address;
}

Address Address::fromIpv6(const unsigned char (&octets)[16])
{
  Address address;
  address.ipv6 = true;
  std::copy(std::begin(octets), std::end(octets), address.bytes.begin());
  return address;
}

bool sameName(std::string_view a, std::string_view b)
{
  a = withoutTrailingDot(a);
  b = withoutTrailingDot(b);
  return a.size() == b.size() &&
         std::equal(a.begin(), a.end(), b.begin(), [](char x, char y) { return lower(x) == lower(y); });
}

bool isLocalName(std::string_view name)
{
  static constexpr std::string_view suffix = ".local";
  name = withoutTrailingDot(name);
  return name.size() > suffix.size() && sameName(name.substr(name.size() - suffix.size()), suffix);
}

std::vector<Address> orderForConnect(const std::vector<Address> &addresses)
{
  std::vector<Address> result;
  for (const bool ipv6 : {false, true}) {
    for (const auto &address : addresses) {
      if (address.ipv6 != ipv6 || isLinkLocal(address))
        continue;
      if (std::find(result.begin(), result.end(), address) == result.end())
        result.push_back(address);
    }
  }
  return result;
}

std::string toString(const Address &address)
{
  char text[64] = {};
  const auto &b = address.bytes;
  if (!address.ipv6) {
    std::snprintf(text, sizeof(text), "%u.%u.%u.%u", b[0], b[1], b[2], b[3]);
    return text;
  }
  std::string out;
  for (int i = 0; i < 16; i += 2) {
    std::snprintf(text, sizeof(text), "%s%x", i == 0 ? "" : ":", (b[i] << 8) | b[i + 1]);
    out += text;
  }
  return out;
}

} // namespace deskflow::arch::mdns
