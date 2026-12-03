/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

// Windows backend: the DNS-SD API in windns.h (Windows 10 1809 and later).
//
// Its callbacks run on system thread-pool threads. They never touch the backend object
// directly: each request carries a numeric id as its context, the id is looked up in a
// mutex-protected table, and the result is queued to the backend's (GUI) thread.
// A callback that arrives after the backend was destroyed finds no entry and only frees its data.

// The DNS-SD functions are declared only for Windows 10 targets.
#if !defined(_WIN32_WINNT) || _WIN32_WINNT < 0x0A00
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif

#include "ServiceDiscovery.h"

#include <QDebug>
#include <QHash>
#include <QMetaObject>
#include <QMutex>
#include <QMutexLocker>
#include <QSysInfo>

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include <windows.h>

#include <windns.h>

namespace deskflow::gui::discovery {

namespace {

const auto kDomainSuffix = QStringLiteral("._burrow._tcp.local");

class WinDnsServiceDiscovery;

enum class RequestKind
{
  Register,
  Browse,
  Resolve
};

struct Request
{
  WinDnsServiceDiscovery *owner = nullptr;
  RequestKind kind = RequestKind::Register;
  QString instanceName;
};

QMutex g_requestsMutex;
QHash<quintptr, Request> g_requests;
quintptr g_nextRequestId = 1;

quintptr addRequest(WinDnsServiceDiscovery *owner, RequestKind kind, const QString &instanceName = {})
{
  QMutexLocker lock(&g_requestsMutex);
  const auto id = g_nextRequestId++;
  g_requests.insert(id, Request{owner, kind, instanceName});
  return id;
}

void removeRequest(quintptr id)
{
  QMutexLocker lock(&g_requestsMutex);
  g_requests.remove(id);
}

PVOID toContext(quintptr id)
{
  return reinterpret_cast<PVOID>(id);
}

quintptr fromContext(PVOID context)
{
  return reinterpret_cast<quintptr>(context);
}

QString fromWide(PCWSTR text)
{
  return text ? QString::fromWCharArray(text) : QString();
}

//! "Office Mac._burrow._tcp.local" -> "Office Mac"
QString instanceFromFullName(const QString &fullName)
{
  QString name = fullName;
  while (name.endsWith(QLatin1Char('.')))
    name.chop(1);
  if (name.endsWith(kDomainSuffix, Qt::CaseInsensitive))
    name.chop(kDomainSuffix.size());
  return unescapeDnsLabel(name);
}

//! "Office.Mac" -> "Office\\.Mac", so the label boundary stays where it belongs.
QString escapeLabel(const QString &label)
{
  QString escaped;
  for (const auto c : label) {
    if (c == QLatin1Char('.') || c == QLatin1Char('\\'))
      escaped.append(QLatin1Char('\\'));
    escaped.append(c);
  }
  return escaped;
}

class WinDnsServiceDiscovery : public ServiceDiscovery
{
public:
  using ServiceDiscovery::ServiceDiscovery;

  ~WinDnsServiceDiscovery() override
  {
    stopBrowsing();
    unregisterService();
  }

  bool isSupported() const override
  {
    return true;
  }

  void registerService(const ServiceRegistration &registration) override
  {
    unregisterService();

    const auto serviceName = (escapeLabel(registration.instanceName) + kDomainSuffix).toStdWString();
    const auto hostName = (QSysInfo::machineHostName() + QStringLiteral(".local")).toStdWString();

    std::vector<std::wstring> keyStorage;
    std::vector<std::wstring> valueStorage;
    for (auto it = registration.txt.cbegin(); it != registration.txt.cend(); ++it) {
      keyStorage.push_back(it.key().toStdWString());
      valueStorage.push_back(it.value().toStdWString());
    }
    std::vector<PCWSTR> keys;
    std::vector<PCWSTR> values;
    for (size_t i = 0; i < keyStorage.size(); ++i) {
      keys.push_back(keyStorage[i].c_str());
      values.push_back(valueStorage[i].c_str());
    }

    m_instance = DnsServiceConstructInstance(
        serviceName.c_str(), hostName.c_str(), nullptr, nullptr, registration.port, 0, 0,
        static_cast<DWORD>(keys.size()), keys.empty() ? nullptr : keys.data(), values.empty() ? nullptr : values.data()
    );
    if (!m_instance) {
      Q_EMIT registrationFailed(QStringLiteral("DnsServiceConstructInstance failed"));
      return;
    }

    m_registerId = addRequest(this, RequestKind::Register, registration.instanceName);
    m_registerRequest = {};
    m_registerRequest.Version = DNS_QUERY_REQUEST_VERSION1;
    m_registerRequest.InterfaceIndex = 0;
    m_registerRequest.pServiceInstance = m_instance;
    m_registerRequest.pRegisterCompletionCallback = &WinDnsServiceDiscovery::registerComplete;
    m_registerRequest.pQueryContext = toContext(m_registerId);
    m_registerRequest.hCredentials = nullptr;
    m_registerRequest.unicastEnabled = FALSE;

    if (const auto status = DnsServiceRegister(&m_registerRequest, nullptr); status != DNS_REQUEST_PENDING) {
      removeRequest(m_registerId);
      m_registerId = 0;
      DnsServiceFreeInstance(m_instance);
      m_instance = nullptr;
      Q_EMIT registrationFailed(QStringLiteral("DnsServiceRegister failed with error %1").arg(status));
    }
  }

  void unregisterService() override
  {
    if (!m_instance)
      return;

    removeRequest(m_registerId);
    m_registerId = 0;
    // The completion callback also runs for the deregistration; a null context makes it only free its data.
    m_registerRequest.pQueryContext = nullptr;
    DnsServiceDeRegister(&m_registerRequest, nullptr);
    DnsServiceFreeInstance(m_instance);
    m_instance = nullptr;
  }

  void startBrowsing() override
  {
    if (m_browsing)
      return;

    m_browseId = addRequest(this, RequestKind::Browse);
    DNS_SERVICE_BROWSE_REQUEST request = {};
    request.Version = DNS_QUERY_REQUEST_VERSION1;
    request.InterfaceIndex = 0;
    request.QueryName = m_browseQuery.c_str();
    request.pBrowseCallback = &WinDnsServiceDiscovery::browseCallback;
    request.pQueryContext = toContext(m_browseId);

    m_browseCancel = {};
    if (const auto status = DnsServiceBrowse(&request, &m_browseCancel); status != DNS_REQUEST_PENDING) {
      removeRequest(m_browseId);
      m_browseId = 0;
      Q_EMIT browseFailed(QStringLiteral("DnsServiceBrowse failed with error %1").arg(status));
      return;
    }
    m_browsing = true;
  }

  void stopBrowsing() override
  {
    const auto names = m_resolves.keys();
    for (const auto &name : names)
      cancelResolve(name);

    if (!m_browsing)
      return;
    removeRequest(m_browseId);
    m_browseId = 0;
    DnsServiceBrowseCancel(&m_browseCancel);
    m_browsing = false;
  }

private:
  struct Resolve
  {
    quintptr id = 0;
    std::wstring queryName;
    DNS_SERVICE_CANCEL cancel = {};
  };

  void handleBrowseRecord(const QString &fullName, bool removed)
  {
    const auto instanceName = instanceFromFullName(fullName);
    if (removed) {
      cancelResolve(instanceName);
      Q_EMIT serviceRemoved(instanceName, 0);
      return;
    }
    startResolve(instanceName, fullName);
  }

  void startResolve(const QString &instanceName, const QString &fullName)
  {
    if (m_resolves.contains(instanceName))
      return;

    auto resolve = std::make_unique<Resolve>();
    resolve->id = addRequest(this, RequestKind::Resolve, instanceName);
    resolve->queryName = fullName.toStdWString();

    DNS_SERVICE_RESOLVE_REQUEST request = {};
    request.Version = DNS_QUERY_REQUEST_VERSION1;
    request.InterfaceIndex = 0;
    request.QueryName = resolve->queryName.data();
    request.pResolveCompletionCallback = &WinDnsServiceDiscovery::resolveComplete;
    request.pQueryContext = toContext(resolve->id);

    if (const auto status = DnsServiceResolve(&request, &resolve->cancel); status != DNS_REQUEST_PENDING) {
      qWarning() << "mdns: DnsServiceResolve failed for" << instanceName << "error" << status;
      removeRequest(resolve->id);
      return;
    }
    m_resolves.insert(instanceName, resolve.release());
  }

  void cancelResolve(const QString &instanceName)
  {
    if (auto *resolve = m_resolves.take(instanceName)) {
      removeRequest(resolve->id);
      DnsServiceResolveCancel(&resolve->cancel);
      delete resolve;
    }
  }

  void finishResolve(const QString &instanceName)
  {
    if (auto *resolve = m_resolves.take(instanceName)) {
      removeRequest(resolve->id);
      delete resolve;
    }
  }

  void handleResolved(const ResolvedService &service)
  {
    finishResolve(service.instanceName);
    Q_EMIT serviceResolved(service);
  }

  /**
   * Queue fn to the owner's thread if the request is still known. The table lock is held while
   * posting, so the owner can't finish destruction in between; Qt drops events queued to an
   * object that is deleted later.
   */
  static void postToOwner(PVOID context, std::function<void(WinDnsServiceDiscovery *, const Request &)> fn)
  {
    QMutexLocker lock(&g_requestsMutex);
    const auto it = g_requests.constFind(fromContext(context));
    if (it == g_requests.cend() || !it->owner)
      return;
    const Request request = *it;
    QMetaObject::invokeMethod(
        request.owner, [request, fn = std::move(fn)] { fn(request.owner, request); }, Qt::QueuedConnection
    );
  }

  static VOID WINAPI registerComplete(DWORD status, PVOID context, PDNS_SERVICE_INSTANCE instance)
  {
    QString actualName;
    if (instance) {
      actualName = instanceFromFullName(fromWide(instance->pszInstanceName));
      DnsServiceFreeInstance(instance);
    }

    if (!context)
      return;
    postToOwner(context, [status, actualName](WinDnsServiceDiscovery *owner, const Request &request) {
      if (status == ERROR_SUCCESS)
        Q_EMIT owner->registered(actualName.isEmpty() ? request.instanceName : actualName);
      else
        Q_EMIT owner->registrationFailed(QStringLiteral("registration failed with error %1").arg(status));
    });
  }

  static VOID WINAPI browseCallback(DWORD status, PVOID context, PDNS_RECORD records)
  {
    struct Change
    {
      QString fullName;
      bool removed;
    };
    QList<Change> changes;
    for (auto record = records; record; record = record->pNext) {
      if (record->wType == DNS_TYPE_PTR && record->Data.PTR.pNameHost)
        changes.append({fromWide(record->Data.PTR.pNameHost), record->dwTtl == 0});
    }
    if (records)
      DnsRecordListFree(records, DnsFreeRecordList);

    postToOwner(context, [status, changes](WinDnsServiceDiscovery *owner, const Request &) {
      if (status != ERROR_SUCCESS) {
        if (status != ERROR_CANCELLED)
          Q_EMIT owner->browseFailed(QStringLiteral("browse failed with error %1").arg(status));
        return;
      }
      for (const auto &change : changes)
        owner->handleBrowseRecord(change.fullName, change.removed);
    });
  }

  static VOID WINAPI resolveComplete(DWORD status, PVOID context, PDNS_SERVICE_INSTANCE instance)
  {
    ResolvedService service;
    if (instance) {
      service.host = fromWide(instance->pszHostName);
      while (service.host.endsWith(QLatin1Char('.')))
        service.host.chop(1);
      service.port = instance->wPort;
      service.interfaceIndex = 0;
      if (instance->ip4Address) {
        const auto ip = reinterpret_cast<const unsigned char *>(instance->ip4Address);
        service.addresses.append(QStringLiteral("%1.%2.%3.%4").arg(ip[0]).arg(ip[1]).arg(ip[2]).arg(ip[3]));
      }
      for (DWORD i = 0; i < instance->dwPropertyCount; ++i) {
        const auto key = fromWide(instance->keys[i]).toLower();
        if (!key.isEmpty() && !service.txt.contains(key))
          service.txt.insert(key, fromWide(instance->values[i]));
      }
      DnsServiceFreeInstance(instance);
    }

    postToOwner(context, [status, service](WinDnsServiceDiscovery *owner, const Request &request) {
      auto resolved = service;
      resolved.instanceName = request.instanceName;
      if (status != ERROR_SUCCESS) {
        owner->finishResolve(resolved.instanceName);
        if (status != ERROR_CANCELLED)
          qWarning() << "mdns: resolve failed for" << resolved.instanceName << "error" << status;
        return;
      }
      owner->handleResolved(resolved);
    });
  }

  std::wstring m_browseQuery = kDomainSuffix.mid(1).toStdWString();
  PDNS_SERVICE_INSTANCE m_instance = nullptr;
  DNS_SERVICE_REGISTER_REQUEST m_registerRequest = {};
  quintptr m_registerId = 0;
  DNS_SERVICE_CANCEL m_browseCancel = {};
  quintptr m_browseId = 0;
  bool m_browsing = false;
  QHash<QString, Resolve *> m_resolves;
};

} // namespace

ServiceDiscovery *ServiceDiscovery::create(QObject *parent)
{
  return new WinDnsServiceDiscovery(parent);
}

} // namespace deskflow::gui::discovery
