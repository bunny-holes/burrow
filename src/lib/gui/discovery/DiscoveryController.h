/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "DiscoveredServerList.h"
#include "ServiceDiscovery.h"

#include <QObject>
#include <QTimer>

namespace deskflow::gui::discovery {

/**
 * @brief Advertises this computer and, in client mode, collects the Burrow servers on the network.
 *
 * The registration follows the settings: advertised name (defaults to the computer name),
 * mode, port and the TLS certificate fingerprint. It is redone whenever one of them changes.
 */
class DiscoveryController : public QObject
{
  Q_OBJECT
public:
  explicit DiscoveryController(QObject *parent = nullptr);

  DiscoveredServerList *servers() const
  {
    return m_servers;
  }

  bool isSupported() const;

  //! The name actually advertised, or empty when not advertising.
  QString advertisedName() const
  {
    return m_advertisedName;
  }

  //! Browse for servers while enabled; the list is emptied when browsing stops.
  void setBrowsing(bool browsing);

  //! Re-read the settings and the certificate and update the registration if anything changed.
  void refresh();

  //! The registration the current settings ask for; nullopt when advertising is off.
  static std::optional<ServiceRegistration> registrationFromSettings();

Q_SIGNALS:
  void advertisedNameChanged(const QString &name);

private:
  void settingsChanged(const QString &key);
  void serviceResolved(const ResolvedService &service);
  void setAdvertisedName(const QString &name);

  ServiceDiscovery *m_backend = nullptr;
  DiscoveredServerList *m_servers = nullptr;
  QTimer m_refreshTimer;
  std::optional<ServiceRegistration> m_registration;
  QString m_advertisedName;
  bool m_browsing = false;
};

} // namespace deskflow::gui::discovery
