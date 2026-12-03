/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

// Registers and browses through the real platform backend. It needs a working mDNS responder,
// so it is skipped unless BURROW_LIVE_MDNS_TEST=1. Optional:
//   BURROW_LIVE_MDNS_NAME     instance name to advertise (default "Burrow Live Test <pid>")
//   BURROW_LIVE_MDNS_HOLD_MS  keep the registration up this long after it was found, to inspect it with dns-sd

#include "ServiceDiscoveryLiveTests.h"

#include "gui/discovery/ServiceDiscovery.h"

#include <QCoreApplication>
#include <QTest>

using namespace deskflow::gui::discovery;

void ServiceDiscoveryLiveTests::registerAndBrowse()
{
  if (qEnvironmentVariable("BURROW_LIVE_MDNS_TEST") != QStringLiteral("1"))
    QSKIP("set BURROW_LIVE_MDNS_TEST=1 to run against the real mDNS responder");

  auto *discovery = ServiceDiscovery::create(this);
  if (!discovery->isSupported())
    QSKIP("no DNS-SD backend on this platform");

  QString name = qEnvironmentVariable("BURROW_LIVE_MDNS_NAME");
  if (name.isEmpty())
    name = QStringLiteral("Burrow Live Test %1").arg(QCoreApplication::applicationPid());

  ServiceInfo info;
  info.name = name;
  info.mode = TxtMode::Server;
  info.protocol = QStringLiteral("1.10");
  info.fingerprint = QByteArray::fromHex("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff");

  ServiceRegistration registration;
  registration.instanceName = name;
  registration.port = 24899;
  registration.txt = info.toTxt();

  QString registeredName;
  QString failure;
  QList<ResolvedService> found;
  QStringList removed;
  connect(discovery, &ServiceDiscovery::registered, this, [&](const QString &n) { registeredName = n; });
  connect(discovery, &ServiceDiscovery::registrationFailed, this, [&](const QString &e) { failure = e; });
  connect(discovery, &ServiceDiscovery::browseFailed, this, [&](const QString &e) { failure = e; });
  connect(discovery, &ServiceDiscovery::serviceResolved, this, [&](const ResolvedService &s) { found.append(s); });
  connect(discovery, &ServiceDiscovery::serviceRemoved, this, [&](const QString &n, quint32) { removed.append(n); });

  discovery->registerService(registration);
  QTRY_VERIFY_WITH_TIMEOUT(!registeredName.isEmpty() || !failure.isEmpty(), 10000);
  QVERIFY2(failure.isEmpty(), qPrintable(failure));
  qInfo().noquote() << "registered as:" << registeredName;

  discovery->startBrowsing();
  const auto ours = [&] {
    for (const auto &s : std::as_const(found)) {
      if (s.instanceName == registeredName)
        return true;
    }
    return false;
  };
  QTRY_VERIFY_WITH_TIMEOUT(ours() || !failure.isEmpty(), 10000);
  QVERIFY2(failure.isEmpty(), qPrintable(failure));

  for (const auto &s : std::as_const(found)) {
    qInfo().noquote() << "found:" << s.instanceName << "host:" << s.host << "port:" << s.port
                      << "interface:" << s.interfaceIndex << "txt:" << s.txt;
    if (s.instanceName != registeredName)
      continue;
    QCOMPARE(s.port, registration.port);
    QVERIFY(!s.host.isEmpty());
    QCOMPARE(ServiceInfo::fromTxt(s.txt), info);
  }

  if (const int holdMs = qEnvironmentVariableIntValue("BURROW_LIVE_MDNS_HOLD_MS"); holdMs > 0) {
    qInfo() << "holding the registration for" << holdMs << "ms";
    QTest::qWait(holdMs);
  }

  discovery->unregisterService();
  QTRY_VERIFY_WITH_TIMEOUT(removed.contains(registeredName), 10000);
  qInfo().noquote() << "removal seen for:" << registeredName;
  discovery->stopBrowsing();
}

QTEST_MAIN(ServiceDiscoveryLiveTests)
