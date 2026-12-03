/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "DiscoveredServerList.h"

namespace deskflow::gui::discovery {

DiscoveredServer DiscoveredServer::fromResolved(const ResolvedService &service)
{
  DiscoveredServer server;
  server.instanceName = service.instanceName;
  server.host = service.host;
  while (server.host.endsWith(QLatin1Char('.')))
    server.host.chop(1);
  server.port = service.port;
  server.addresses = service.addresses;
  server.info = ServiceInfo::fromTxt(service.txt);
  return server;
}

QString DiscoveredServer::connectAddress(quint16 defaultPort) const
{
  QString address = host;
  if (address.isEmpty() && !addresses.isEmpty())
    address = addresses.first();
  if (address.isEmpty())
    return {};

  if (address.contains(QLatin1Char(':')))
    address = QStringLiteral("[%1]").arg(address);
  if (port != 0 && port != defaultPort)
    address.append(QStringLiteral(":%1").arg(port));
  return address;
}

int DiscoveredServerList::rowCount(const QModelIndex &parent) const
{
  return parent.isValid() ? 0 : static_cast<int>(m_servers.size());
}

QVariant DiscoveredServerList::data(const QModelIndex &index, int role) const
{
  if (!index.isValid() || index.row() >= m_servers.size())
    return {};

  const auto &server = m_servers.at(index.row());
  switch (role) {
  case Qt::DisplayRole:
    return QStringLiteral("%1 (%2:%3)").arg(server.instanceName, server.host).arg(server.port);
  case InstanceNameRole:
    return server.instanceName;
  case HostRole:
    return server.host;
  case PortRole:
    return server.port;
  case ModeRole:
    return server.info.mode;
  case FingerprintRole:
    return server.info.fingerprint;
  default:
    return {};
  }
}

int DiscoveredServerList::indexOf(const QString &instanceName) const
{
  for (int i = 0; i < m_servers.size(); ++i) {
    if (m_servers.at(i).instanceName.compare(instanceName, Qt::CaseInsensitive) == 0)
      return i;
  }
  return -1;
}

void DiscoveredServerList::upsert(const DiscoveredServer &server, quint32 interfaceIndex)
{
  if (server.instanceName.isEmpty())
    return;

  if (const int row = indexOf(server.instanceName); row >= 0) {
    m_interfaces[row].insert(interfaceIndex);
    if (m_servers.at(row) == server)
      return;
    m_servers[row] = server;
    Q_EMIT dataChanged(index(row), index(row));
    return;
  }

  // Keep rows sorted by name so the list doesn't jump around as answers arrive.
  int row = 0;
  while (row < m_servers.size() && m_servers.at(row).instanceName.compare(server.instanceName, Qt::CaseInsensitive) < 0)
    ++row;

  beginInsertRows(QModelIndex(), row, row);
  m_servers.insert(row, server);
  m_interfaces.insert(row, {interfaceIndex});
  endInsertRows();
}

void DiscoveredServerList::remove(const QString &instanceName, quint32 interfaceIndex)
{
  const int row = indexOf(instanceName);
  if (row < 0)
    return;

  m_interfaces[row].remove(interfaceIndex);
  if (!m_interfaces.at(row).isEmpty())
    return;

  beginRemoveRows(QModelIndex(), row, row);
  m_servers.removeAt(row);
  m_interfaces.removeAt(row);
  endRemoveRows();
}

void DiscoveredServerList::clear()
{
  if (m_servers.isEmpty())
    return;
  beginResetModel();
  m_servers.clear();
  m_interfaces.clear();
  endResetModel();
}

} // namespace deskflow::gui::discovery
