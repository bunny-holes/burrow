/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "ServiceTxt.h"

#include <QObject>
#include <QStringList>

namespace deskflow::gui::discovery {

//! What this computer advertises.
struct ServiceRegistration
{
  QString instanceName;
  quint16 port = 0;
  TxtMap txt;

  bool operator==(const ServiceRegistration &other) const = default;
};

//! A Burrow computer found on the network, after its host, port and TXT record were resolved.
struct ResolvedService
{
  QString instanceName;
  //! Advertised host name, such as "office-mac.local"; no trailing dot.
  QString host;
  quint16 port = 0;
  //! IP addresses, when the backend reports them.
  QStringList addresses;
  TxtMap txt;
  //! Network interface it was seen on; 0 when the backend does not say.
  quint32 interfaceIndex = 0;
};

/**
 * @brief One small interface over the platform DNS-SD APIs.
 *
 * All signals are emitted on the thread that owns the object (the GUI thread).
 * Use create() to get the backend for the current platform.
 */
class ServiceDiscovery : public QObject
{
  Q_OBJECT
public:
  using QObject::QObject;
  ~ServiceDiscovery() override = default;

  static ServiceDiscovery *create(QObject *parent = nullptr);

  //! false for the no-op backend.
  virtual bool isSupported() const = 0;

  //! Advertise this computer; replaces an earlier registration.
  virtual void registerService(const ServiceRegistration &registration) = 0;
  virtual void unregisterService() = 0;

  //! Browse for kServiceType and resolve every instance found.
  virtual void startBrowsing() = 0;
  virtual void stopBrowsing() = 0;

Q_SIGNALS:
  //! The registration is live; name can differ from the one asked for after a name conflict.
  void registered(const QString &instanceName);
  void registrationFailed(const QString &error);
  void serviceResolved(const deskflow::gui::discovery::ResolvedService &service);
  void serviceRemoved(const QString &instanceName, quint32 interfaceIndex);
  void browseFailed(const QString &error);
};

} // namespace deskflow::gui::discovery
