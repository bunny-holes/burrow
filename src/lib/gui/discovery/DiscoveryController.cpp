/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "DiscoveryController.h"

#include "common/Settings.h"
#include "deskflow/ProtocolTypes.h"
#include "gui/TlsUtility.h"

namespace deskflow::gui::discovery {

DiscoveryController::DiscoveryController(QObject *parent)
    : QObject(parent),
      m_backend{ServiceDiscovery::create(this)},
      m_servers{new DiscoveredServerList(this)}
{
  // Several settings often change together (for example when the settings dialog is accepted).
  m_refreshTimer.setSingleShot(true);
  m_refreshTimer.setInterval(0);
  connect(&m_refreshTimer, &QTimer::timeout, this, &DiscoveryController::refresh);

  connect(Settings::instance(), &Settings::settingsChanged, this, &DiscoveryController::settingsChanged);
  connect(m_backend, &ServiceDiscovery::serviceResolved, this, &DiscoveryController::serviceResolved);
  connect(m_backend, &ServiceDiscovery::serviceRemoved, m_servers, &DiscoveredServerList::remove);
  connect(m_backend, &ServiceDiscovery::registered, this, [this](const QString &name) {
    qInfo().noquote() << "mdns: advertising this computer as" << name;
    setAdvertisedName(name);
  });
  connect(m_backend, &ServiceDiscovery::registrationFailed, this, [this](const QString &error) {
    qWarning().noquote() << "mdns: could not advertise this computer:" << error;
    m_registration.reset();
    setAdvertisedName({});
  });
  connect(m_backend, &ServiceDiscovery::browseFailed, this, [](const QString &error) {
    qWarning().noquote() << "mdns: could not browse for servers:" << error;
  });

  m_refreshTimer.start();
}

bool DiscoveryController::isSupported() const
{
  return m_backend->isSupported();
}

std::optional<ServiceRegistration> DiscoveryController::registrationFromSettings()
{
  if (!Settings::value(Settings::Core::Advertise).toBool())
    return std::nullopt;

  const auto mode = Settings::value(Settings::Core::CoreMode).value<Settings::CoreMode>();
  if (mode != Settings::CoreMode::Server && mode != Settings::CoreMode::Client)
    return std::nullopt;

  QString name = truncateInstanceName(Settings::value(Settings::Core::AdvertisedName).toString());
  if (name.isEmpty())
    name = truncateInstanceName(Settings::value(Settings::Core::ComputerName).toString());
  if (name.isEmpty())
    return std::nullopt;

  ServiceInfo info;
  info.name = Settings::value(Settings::Core::ComputerName).toString();
  info.mode = mode == Settings::CoreMode::Server ? TxtMode::Server : TxtMode::Client;
  info.protocol = QStringLiteral("%1.%2").arg(kProtocolMajorVersion).arg(kProtocolMinorVersion);
  if (TlsUtility::isEnabled())
    info.fingerprint = TlsUtility::certFingerprint();

  ServiceRegistration registration;
  registration.instanceName = name;
  registration.port = static_cast<quint16>(Settings::value(Settings::Core::Port).toUInt());
  registration.txt = info.toTxt();
  return registration;
}

void DiscoveryController::refresh()
{
  const auto registration = registrationFromSettings();
  if (registration == m_registration)
    return;

  m_registration = registration;
  if (registration) {
    m_backend->registerService(*registration);
  } else {
    m_backend->unregisterService();
    setAdvertisedName({});
  }
}

void DiscoveryController::setBrowsing(bool browsing)
{
  if (m_browsing == browsing)
    return;
  m_browsing = browsing;
  if (browsing) {
    m_backend->startBrowsing();
  } else {
    m_backend->stopBrowsing();
    m_servers->clear();
  }
}

void DiscoveryController::settingsChanged(const QString &key)
{
  static const QStringList keys = {
      Settings::Core::Advertise,       Settings::Core::AdvertisedName, Settings::Core::ComputerName,
      Settings::Core::CoreMode,        Settings::Core::Port,           Settings::Security::TlsEnabled,
      Settings::Security::Certificate,
  };
  if (keys.contains(key))
    m_refreshTimer.start();
}

void DiscoveryController::serviceResolved(const ResolvedService &service)
{
  const auto server = DiscoveredServer::fromResolved(service);

  // Only servers are useful to a client; a missing mode is treated as a server.
  if (!server.info.mode.isEmpty() && server.info.mode != TxtMode::Server) {
    m_servers->remove(service.instanceName, service.interfaceIndex);
    return;
  }
  m_servers->upsert(server, service.interfaceIndex);
}

void DiscoveryController::setAdvertisedName(const QString &name)
{
  if (m_advertisedName == name)
    return;
  m_advertisedName = name;
  Q_EMIT advertisedNameChanged(name);
}

} // namespace deskflow::gui::discovery
