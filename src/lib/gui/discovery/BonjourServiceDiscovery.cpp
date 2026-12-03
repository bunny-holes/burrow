/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

// macOS backend: Bonjour's dns_sd API, driven by the Qt event loop.
//
// Every operation shares one connection to mDNSResponder (kDNSServiceFlagsShareConnection),
// so a single QSocketNotifier on its socket is enough; DNSServiceProcessResult then runs
// the callbacks on the GUI thread.

#include "ServiceDiscovery.h"

#include <QHash>
#include <QLoggingCategory>
#include <QPointer>
#include <QSocketNotifier>
#include <QTimer>

#include <arpa/inet.h>
#include <dns_sd.h>

namespace deskflow::gui::discovery {

namespace {

constexpr int kReconnectDelayMs = 5000;

class BonjourServiceDiscovery : public ServiceDiscovery
{
public:
  explicit BonjourServiceDiscovery(QObject *parent) : ServiceDiscovery(parent)
  {
    m_reconnectTimer.setSingleShot(true);
    m_reconnectTimer.setInterval(kReconnectDelayMs);
    connect(&m_reconnectTimer, &QTimer::timeout, this, &BonjourServiceDiscovery::reconnect);
  }

  ~BonjourServiceDiscovery() override
  {
    disconnectService();
  }

  bool isSupported() const override
  {
    return true;
  }

  void registerService(const ServiceRegistration &registration) override
  {
    m_registration = registration;
    m_wantRegistration = true;
    doRegister();
  }

  void unregisterService() override
  {
    m_wantRegistration = false;
    if (m_registerRef) {
      DNSServiceRefDeallocate(m_registerRef);
      m_registerRef = nullptr;
    }
  }

  void startBrowsing() override
  {
    m_wantBrowsing = true;
    doBrowse();
  }

  void stopBrowsing() override
  {
    m_wantBrowsing = false;
    cancelResolves();
    if (m_browseRef) {
      DNSServiceRefDeallocate(m_browseRef);
      m_browseRef = nullptr;
    }
  }

private:
  struct Resolve
  {
    BonjourServiceDiscovery *owner = nullptr;
    QString name;
    quint32 interfaceIndex = 0;
    DNSServiceRef ref = nullptr;
  };

  static QString resolveKey(const QString &name, quint32 interfaceIndex)
  {
    return QStringLiteral("%1/%2").arg(interfaceIndex).arg(name);
  }

  bool ensureConnection()
  {
    if (m_connection)
      return true;

    if (const auto error = DNSServiceCreateConnection(&m_connection); error != kDNSServiceErr_NoError) {
      m_connection = nullptr;
      qWarning() << "mdns: could not connect to mDNSResponder, error" << error;
      m_reconnectTimer.start();
      return false;
    }

    m_notifier = new QSocketNotifier(DNSServiceRefSockFD(m_connection), QSocketNotifier::Read, this);
    connect(m_notifier, &QSocketNotifier::activated, this, &BonjourServiceDiscovery::processResult);
    return true;
  }

  void disconnectService()
  {
    cancelResolves();
    if (m_registerRef) {
      DNSServiceRefDeallocate(m_registerRef);
      m_registerRef = nullptr;
    }
    if (m_browseRef) {
      DNSServiceRefDeallocate(m_browseRef);
      m_browseRef = nullptr;
    }
    if (m_notifier) {
      m_notifier->setEnabled(false);
      m_notifier->deleteLater();
      m_notifier = nullptr;
    }
    if (m_connection) {
      DNSServiceRefDeallocate(m_connection);
      m_connection = nullptr;
    }
  }

  void reconnect()
  {
    if (m_wantRegistration)
      doRegister();
    if (m_wantBrowsing)
      doBrowse();
  }

  void processResult()
  {
    if (!m_connection)
      return;
    if (const auto error = DNSServiceProcessResult(m_connection); error != kDNSServiceErr_NoError) {
      // mDNSResponder restarted or the connection broke: start over after a short delay.
      qWarning() << "mdns: lost the connection to mDNSResponder, error" << error;
      disconnectService();
      m_reconnectTimer.start();
    }
  }

  void doRegister()
  {
    if (m_registerRef) {
      DNSServiceRefDeallocate(m_registerRef);
      m_registerRef = nullptr;
    }
    if (!ensureConnection())
      return;

    const QByteArray name = m_registration.instanceName.toUtf8();
    const QByteArray type = kServiceType.toUtf8();
    const QByteArray txt = encodeTxt(m_registration.txt);

    DNSServiceRef ref = m_connection;
    const auto error = DNSServiceRegister(
        &ref, kDNSServiceFlagsShareConnection, kDNSServiceInterfaceIndexAny, name.constData(), type.constData(),
        nullptr, nullptr, htons(m_registration.port), static_cast<uint16_t>(txt.size()), txt.constData(),
        &BonjourServiceDiscovery::registerReply, this
    );
    if (error != kDNSServiceErr_NoError) {
      Q_EMIT registrationFailed(QStringLiteral("DNSServiceRegister failed with error %1").arg(error));
      return;
    }
    m_registerRef = ref;
  }

  void doBrowse()
  {
    if (m_browseRef)
      return;
    if (!ensureConnection())
      return;

    const QByteArray type = kServiceType.toUtf8();
    DNSServiceRef ref = m_connection;
    const auto error = DNSServiceBrowse(
        &ref, kDNSServiceFlagsShareConnection, kDNSServiceInterfaceIndexAny, type.constData(), nullptr,
        &BonjourServiceDiscovery::browseReply, this
    );
    if (error != kDNSServiceErr_NoError) {
      Q_EMIT browseFailed(QStringLiteral("DNSServiceBrowse failed with error %1").arg(error));
      return;
    }
    m_browseRef = ref;
  }

  void startResolve(const QString &name, quint32 interfaceIndex, const char *type, const char *domain)
  {
    const auto key = resolveKey(name, interfaceIndex);
    if (m_resolves.contains(key) || !m_connection)
      return;

    auto *resolve = new Resolve{this, name, interfaceIndex, m_connection};
    const QByteArray utf8Name = name.toUtf8();
    const auto error = DNSServiceResolve(
        &resolve->ref, kDNSServiceFlagsShareConnection, interfaceIndex, utf8Name.constData(), type, domain,
        &BonjourServiceDiscovery::resolveReply, resolve
    );
    if (error != kDNSServiceErr_NoError) {
      qWarning() << "mdns: DNSServiceResolve failed for" << name << "error" << error;
      delete resolve;
      return;
    }
    m_resolves.insert(key, resolve);
  }

  void cancelResolve(const QString &key)
  {
    if (auto *resolve = m_resolves.take(key)) {
      DNSServiceRefDeallocate(resolve->ref);
      delete resolve;
    }
  }

  void cancelResolves()
  {
    const auto keys = m_resolves.keys();
    for (const auto &key : keys)
      cancelResolve(key);
  }

  static void DNSSD_API registerReply(
      DNSServiceRef, DNSServiceFlags, DNSServiceErrorType error, const char *name, const char *, const char *,
      void *context
  )
  {
    auto *self = static_cast<BonjourServiceDiscovery *>(context);
    if (error != kDNSServiceErr_NoError) {
      Q_EMIT self->registrationFailed(QStringLiteral("registration failed with error %1").arg(error));
      return;
    }
    Q_EMIT self->registered(QString::fromUtf8(name));
  }

  static void DNSSD_API browseReply(
      DNSServiceRef, DNSServiceFlags flags, uint32_t interfaceIndex, DNSServiceErrorType error, const char *name,
      const char *type, const char *domain, void *context
  )
  {
    auto *self = static_cast<BonjourServiceDiscovery *>(context);
    if (error != kDNSServiceErr_NoError) {
      Q_EMIT self->browseFailed(QStringLiteral("browse failed with error %1").arg(error));
      return;
    }

    const auto instanceName = QString::fromUtf8(name);
    if (flags & kDNSServiceFlagsAdd) {
      self->startResolve(instanceName, interfaceIndex, type, domain);
    } else {
      self->cancelResolve(resolveKey(instanceName, interfaceIndex));
      Q_EMIT self->serviceRemoved(instanceName, interfaceIndex);
    }
  }

  static void DNSSD_API resolveReply(
      DNSServiceRef, DNSServiceFlags, uint32_t interfaceIndex, DNSServiceErrorType error, const char *,
      const char *hostTarget, uint16_t port, uint16_t txtLength, const unsigned char *txtRecord, void *context
  )
  {
    auto *resolve = static_cast<Resolve *>(context);
    auto *self = resolve->owner;
    const auto name = resolve->name;
    const auto key = resolveKey(name, resolve->interfaceIndex);

    // One answer is enough; a new browse event starts a fresh resolve if the service changes.
    self->cancelResolve(key);

    if (error != kDNSServiceErr_NoError) {
      qWarning() << "mdns: resolve failed for" << name << "error" << error;
      return;
    }

    ResolvedService service;
    service.instanceName = name;
    service.host = QString::fromUtf8(hostTarget);
    while (service.host.endsWith(QLatin1Char('.')))
      service.host.chop(1);
    service.port = ntohs(port);
    service.txt = parseTxt(QByteArray(reinterpret_cast<const char *>(txtRecord), txtLength));
    service.interfaceIndex = interfaceIndex;
    Q_EMIT self->serviceResolved(service);
  }

  DNSServiceRef m_connection = nullptr;
  DNSServiceRef m_registerRef = nullptr;
  DNSServiceRef m_browseRef = nullptr;
  QSocketNotifier *m_notifier = nullptr;
  QHash<QString, Resolve *> m_resolves;
  QTimer m_reconnectTimer;

  ServiceRegistration m_registration;
  bool m_wantRegistration = false;
  bool m_wantBrowsing = false;
};

} // namespace

ServiceDiscovery *ServiceDiscovery::create(QObject *parent)
{
  return new BonjourServiceDiscovery(parent);
}

} // namespace deskflow::gui::discovery
