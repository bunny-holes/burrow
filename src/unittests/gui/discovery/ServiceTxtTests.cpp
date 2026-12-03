/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "ServiceTxtTests.h"

#include "gui/discovery/ServiceTxt.h"

using namespace deskflow::gui::discovery;

void ServiceTxtTests::encodeLayout()
{
  TxtMap txt;
  txt.insert(QStringLiteral("mode"), QStringLiteral("server"));
  txt.insert(QStringLiteral("a"), QStringLiteral("1"));

  // QMap keeps keys sorted: "a=1" then "mode=server".
  const QByteArray expected = QByteArray(
      "\x03"
      "a=1"
      "\x0b"
      "mode=server"
  );
  QCOMPARE(encodeTxt(txt), expected);
}

void ServiceTxtTests::encodeEmpty()
{
  QCOMPARE(encodeTxt({}), QByteArray(1, '\0'));
}

void ServiceTxtTests::encodeSkipsInvalid()
{
  TxtMap txt;
  txt.insert(QString(), QStringLiteral("x"));
  txt.insert(QStringLiteral("a=b"), QStringLiteral("x"));
  txt.insert(QStringLiteral("long"), QString(300, QLatin1Char('x')));
  txt.insert(QStringLiteral("ok"), QStringLiteral("yes"));
  QCOMPARE(
      encodeTxt(txt), QByteArray(
                          "\x06"
                          "ok=yes"
                      )
  );
}

void ServiceTxtTests::roundTrip()
{
  TxtMap txt;
  txt.insert(QStringLiteral("name"), QStringLiteral("Büro Mac"));
  txt.insert(QStringLiteral("empty"), QString());
  txt.insert(QStringLiteral("eq"), QStringLiteral("a=b=c"));
  QCOMPARE(parseTxt(encodeTxt(txt)), txt);
}

void ServiceTxtTests::parseRules()
{
  // Upper-case key, repeated key (first wins), boolean key without '=', an empty string, a string with no key.
  const QByteArray data = QByteArray(
      "\x08"
      "MODE=one"
      "\x08"
      "mode=two"
      "\x04"
      "flag"
      "\x00"
      "\x02"
      "=x",
      27
  );
  const auto txt = parseTxt(data);
  QCOMPARE(txt.size(), 2);
  QCOMPARE(txt.value(QStringLiteral("mode")), QStringLiteral("one"));
  QVERIFY(txt.contains(QStringLiteral("flag")));
  QCOMPARE(txt.value(QStringLiteral("flag")), QString());
}

void ServiceTxtTests::parseTruncated()
{
  // The second string claims 9 bytes but only 3 follow.
  const auto txt = parseTxt(QByteArray(
      "\x03"
      "a=1"
      "\x09"
      "b=2"
  ));
  QCOMPARE(txt.size(), 1);
  QCOMPARE(txt.value(QStringLiteral("a")), QStringLiteral("1"));
  QVERIFY(parseTxt({}).isEmpty());
}

void ServiceTxtTests::serviceInfoRoundTrip()
{
  ServiceInfo info;
  info.name = QStringLiteral("office-mac");
  info.mode = TxtMode::Server;
  info.protocol = QStringLiteral("1.10");
  info.fingerprint = QByteArray::fromHex("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff");

  const auto txt = info.toTxt();
  QCOMPARE(txt.value(TxtKey::Version), kTxtVersion);
  QCOMPARE(txt.value(TxtKey::Name), QStringLiteral("office-mac"));
  QCOMPARE(txt.value(TxtKey::Mode), QStringLiteral("server"));
  QCOMPARE(txt.value(TxtKey::Protocol), QStringLiteral("1.10"));
  QCOMPARE(
      txt.value(TxtKey::Fingerprint), QStringLiteral("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff")
  );

  QCOMPARE(ServiceInfo::fromTxt(parseTxt(encodeTxt(txt))), info);

  // TLS off: no fingerprint key at all.
  info.fingerprint.clear();
  QVERIFY(!info.toTxt().contains(TxtKey::Fingerprint));
}

void ServiceTxtTests::serviceInfoBadFingerprint()
{
  TxtMap txt;
  txt.insert(TxtKey::Fingerprint, QStringLiteral("abcd"));
  txt.insert(TxtKey::Mode, QStringLiteral("SERVER"));
  const auto info = ServiceInfo::fromTxt(txt);
  QVERIFY(info.fingerprint.isEmpty());
  QCOMPARE(info.mode, QStringLiteral("server"));

  // Colon separated upper-case hex is accepted too.
  txt.insert(
      TxtKey::Fingerprint,
      QStringLiteral("00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF")
  );
  QCOMPARE(ServiceInfo::fromTxt(txt).fingerprint.size(), 32);
}

void ServiceTxtTests::truncateName()
{
  QCOMPARE(truncateInstanceName(QStringLiteral("  Mac  ")), QStringLiteral("Mac"));
  QCOMPARE(truncateInstanceName(QString(80, QLatin1Char('a'))).size(), 63);

  // 30 two-byte characters (60 bytes) plus a three-byte one fits; a fourth byte would not.
  const QString korean = QString(30, QChar(0x00E9)) + QStringLiteral("한글");
  const auto truncated = truncateInstanceName(korean);
  QVERIFY(truncated.toUtf8().size() <= 63);
  QCOMPARE(truncated, QString(30, QChar(0x00E9)) + QStringLiteral("한"));

  // Never split a surrogate pair.
  const QString emoji = QString(61, QLatin1Char('a')) + QString::fromUtf8("\xF0\x9F\x90\xB0");
  QCOMPARE(truncateInstanceName(emoji), QString(61, QLatin1Char('a')));
}

void ServiceTxtTests::unescapeLabel()
{
  QCOMPARE(unescapeDnsLabel(QStringLiteral("Office\\.Mac\\032Pro")), QStringLiteral("Office.Mac Pro"));
  QCOMPARE(unescapeDnsLabel(QStringLiteral("back\\\\slash")), QStringLiteral("back\\slash"));
  QCOMPARE(unescapeDnsLabel(QStringLiteral("plain")), QStringLiteral("plain"));
}

QTEST_MAIN(ServiceTxtTests)
