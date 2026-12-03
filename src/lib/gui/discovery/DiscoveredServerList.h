/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "ServiceDiscovery.h"

#include <QAbstractListModel>
#include <QSet>

namespace deskflow::gui::discovery {

struct DiscoveredServer
{
  QString instanceName;
  QString host;
  quint16 port = 0;
  QStringList addresses;
  ServiceInfo info;

  static DiscoveredServer fromResolved(const ResolvedService &service);

  /**
   * @brief The address to put in the client's server address field.
   * Prefers the advertised host name over an IP address, so an IP change doesn't break the connection,
   * and adds ":port" only when the port differs from defaultPort.
   */
  QString connectAddress(quint16 defaultPort) const;

  bool operator==(const DiscoveredServer &other) const = default;
};

/**
 * @brief The Burrow computers found on the network, one row per instance name.
 *
 * A computer seen on several network interfaces is listed once and stays listed
 * until it is gone from all of them. Instance names compare case-insensitively, as DNS names do.
 */
class DiscoveredServerList : public QAbstractListModel
{
  Q_OBJECT
public:
  enum Role
  {
    InstanceNameRole = Qt::UserRole + 1,
    HostRole,
    PortRole,
    ModeRole,
    FingerprintRole
  };

  using QAbstractListModel::QAbstractListModel;

  int rowCount(const QModelIndex &parent = QModelIndex()) const override;
  QVariant data(const QModelIndex &index, int role = Qt::DisplayRole) const override;

  //! Add a server seen on interfaceIndex, or update the one with the same instance name.
  void upsert(const DiscoveredServer &server, quint32 interfaceIndex = 0);
  //! Forget that instanceName was seen on interfaceIndex; the row goes when no interface is left.
  void remove(const QString &instanceName, quint32 interfaceIndex = 0);
  void clear();

  int indexOf(const QString &instanceName) const;
  const QList<DiscoveredServer> &servers() const
  {
    return m_servers;
  }

private:
  QList<DiscoveredServer> m_servers;
  QList<QSet<quint32>> m_interfaces;
};

} // namespace deskflow::gui::discovery
