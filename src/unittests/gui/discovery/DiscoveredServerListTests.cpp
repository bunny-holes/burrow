/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "DiscoveredServerListTests.h"

#include "gui/discovery/DiscoveredServerList.h"

#include <QSignalSpy>

using namespace deskflow::gui::discovery;

namespace {

DiscoveredServer server(const QString &name, const QString &host = QStringLiteral("mac.local"), quint16 port = 24800)
{
  DiscoveredServer s;
  s.instanceName = name;
  s.host = host;
  s.port = port;
  s.info.mode = TxtMode::Server;
  return s;
}

} // namespace

void DiscoveredServerListTests::addSorted()
{
  DiscoveredServerList list;
  QSignalSpy inserted(&list, &QAbstractItemModel::rowsInserted);
  list.upsert(server(QStringLiteral("Zeta")));
  list.upsert(server(QStringLiteral("alpha")));
  list.upsert(server(QStringLiteral("Mid")));

  QCOMPARE(inserted.count(), 3);
  QCOMPARE(list.rowCount(), 3);
  QCOMPARE(list.servers().at(0).instanceName, QStringLiteral("alpha"));
  QCOMPARE(list.servers().at(1).instanceName, QStringLiteral("Mid"));
  QCOMPARE(list.servers().at(2).instanceName, QStringLiteral("Zeta"));
  QCOMPARE(list.data(list.index(0), DiscoveredServerList::HostRole).toString(), QStringLiteral("mac.local"));

  // An entry without a name is ignored.
  list.upsert(server(QString()));
  QCOMPARE(list.rowCount(), 3);
}

void DiscoveredServerListTests::updateInPlace()
{
  DiscoveredServerList list;
  list.upsert(server(QStringLiteral("Office")));
  QSignalSpy changed(&list, &QAbstractItemModel::dataChanged);
  QSignalSpy inserted(&list, &QAbstractItemModel::rowsInserted);

  // Same data: nothing to report.
  list.upsert(server(QStringLiteral("Office")));
  QCOMPARE(changed.count(), 0);

  list.upsert(server(QStringLiteral("Office"), QStringLiteral("office.local"), 24801));
  QCOMPARE(changed.count(), 1);
  QCOMPARE(inserted.count(), 0);
  QCOMPARE(list.rowCount(), 1);
  QCOMPARE(list.servers().first().host, QStringLiteral("office.local"));
  QCOMPARE(list.servers().first().port, 24801);
}

void DiscoveredServerListTests::dedupCaseInsensitive()
{
  DiscoveredServerList list;
  list.upsert(server(QStringLiteral("Office")), 4);
  list.upsert(server(QStringLiteral("office")), 7);
  QCOMPARE(list.rowCount(), 1);
  QCOMPARE(list.indexOf(QStringLiteral("OFFICE")), 0);
}

void DiscoveredServerListTests::removeAcrossInterfaces()
{
  DiscoveredServerList list;
  QSignalSpy removed(&list, &QAbstractItemModel::rowsRemoved);

  // Seen on Wi-Fi (4) and Ethernet (7): listed once, kept until gone from both.
  list.upsert(server(QStringLiteral("Office")), 4);
  list.upsert(server(QStringLiteral("Office")), 7);
  QCOMPARE(list.rowCount(), 1);

  list.remove(QStringLiteral("Office"), 4);
  QCOMPARE(list.rowCount(), 1);
  QCOMPARE(removed.count(), 0);

  list.remove(QStringLiteral("office"), 7);
  QCOMPARE(list.rowCount(), 0);
  QCOMPARE(removed.count(), 1);
}

void DiscoveredServerListTests::removeUnknown()
{
  DiscoveredServerList list;
  list.upsert(server(QStringLiteral("Office")), 4);
  list.remove(QStringLiteral("Other"), 4);
  list.remove(QStringLiteral("Office"), 9);
  QCOMPARE(list.rowCount(), 1);
}

void DiscoveredServerListTests::clear()
{
  DiscoveredServerList list;
  QSignalSpy reset(&list, &QAbstractItemModel::modelReset);
  list.clear();
  QCOMPARE(reset.count(), 0);
  list.upsert(server(QStringLiteral("A")));
  list.upsert(server(QStringLiteral("B")));
  list.clear();
  QCOMPARE(reset.count(), 1);
  QCOMPARE(list.rowCount(), 0);
}

void DiscoveredServerListTests::fromResolved()
{
  ResolvedService resolved;
  resolved.instanceName = QStringLiteral("Office");
  resolved.host = QStringLiteral("office-mac.local.");
  resolved.port = 24800;
  resolved.txt.insert(TxtKey::Mode, QStringLiteral("server"));
  resolved.txt.insert(TxtKey::Protocol, QStringLiteral("1.10"));

  const auto s = DiscoveredServer::fromResolved(resolved);
  QCOMPARE(s.host, QStringLiteral("office-mac.local"));
  QCOMPARE(s.info.mode, QStringLiteral("server"));
  QCOMPARE(s.info.protocol, QStringLiteral("1.10"));
}

void DiscoveredServerListTests::connectAddress()
{
  auto s = server(QStringLiteral("Office"), QStringLiteral("office-mac.local"), 24800);
  s.addresses = {QStringLiteral("192.168.1.20")};

  // The host name wins over the IP address, and the default port is left out.
  QCOMPARE(s.connectAddress(24800), QStringLiteral("office-mac.local"));
  QCOMPARE(s.connectAddress(24900), QStringLiteral("office-mac.local:24800"));

  s.host.clear();
  QCOMPARE(s.connectAddress(24800), QStringLiteral("192.168.1.20"));

  s.addresses = {QStringLiteral("fe80::1")};
  s.port = 24801;
  QCOMPARE(s.connectAddress(24800), QStringLiteral("[fe80::1]:24801"));

  s.addresses.clear();
  QVERIFY(s.connectAddress(24800).isEmpty());
}

QTEST_MAIN(DiscoveredServerListTests)
