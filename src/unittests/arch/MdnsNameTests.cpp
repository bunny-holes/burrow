/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "MdnsNameTests.h"

#include "arch/MdnsName.h"

using namespace deskflow::arch::mdns;

namespace {

Address v4(unsigned char a, unsigned char b, unsigned char c, unsigned char d)
{
  const unsigned char octets[4] = {a, b, c, d};
  return Address::fromIpv4(octets);
}

Address v6(unsigned char first, unsigned char second, unsigned char last)
{
  unsigned char octets[16] = {};
  octets[0] = first;
  octets[1] = second;
  octets[15] = last;
  return Address::fromIpv6(octets);
}

} // namespace

void MdnsNameTests::localNames()
{
  QVERIFY(isLocalName("macpro-xiyo.local"));
  QVERIFY(isLocalName("macpro-xiyo.local."));
  QVERIFY(isLocalName("Office-Mac.LOCAL"));
  QVERIFY(isLocalName("a.b.local"));

  QVERIFY(!isLocalName("local"));
  QVERIFY(!isLocalName(".local"));
  QVERIFY(!isLocalName("local."));
  QVERIFY(!isLocalName("mac.local.example.com"));
  QVERIFY(!isLocalName("maclocal"));
  QVERIFY(!isLocalName("10.10.10.171"));
  QVERIFY(!isLocalName(""));
}

void MdnsNameTests::sameName()
{
  QVERIFY(deskflow::arch::mdns::sameName("MacPro.local.", "macpro.local"));
  QVERIFY(deskflow::arch::mdns::sameName("macpro.local", "MACPRO.LOCAL."));
  QVERIFY(!deskflow::arch::mdns::sameName("macpro.local", "macpro2.local"));
  QVERIFY(!deskflow::arch::mdns::sameName("macpro.local", "macpro.local.."));
}

void MdnsNameTests::orderForConnect()
{
  const auto linkLocal = v6(0xfe, 0x80, 1);
  const auto linkLocalHigh = v6(0xfe, 0xbf, 2); // still fe80::/10
  const auto notLinkLocal = v6(0xfe, 0xc0, 3);  // fec0::, outside fe80::/10
  const auto ula = v6(0xfd, 0x26, 4);
  const auto ipv4 = v4(10, 10, 10, 171);
  const auto ipv4b = v4(192, 168, 1, 20);

  const auto ordered =
      deskflow::arch::mdns::orderForConnect({linkLocal, ula, ipv4, ula, linkLocalHigh, ipv4b, ipv4, notLinkLocal});
  const std::vector<Address> expected = {ipv4, ipv4b, ula, notLinkLocal};
  QVERIFY(ordered == expected);

  QVERIFY(deskflow::arch::mdns::orderForConnect({linkLocal}).empty());
  QVERIFY(deskflow::arch::mdns::orderForConnect({}).empty());
}

void MdnsNameTests::toString()
{
  QCOMPARE(QString::fromStdString(deskflow::arch::mdns::toString(v4(10, 10, 10, 171))), QStringLiteral("10.10.10.171"));
  QCOMPARE(
      QString::fromStdString(deskflow::arch::mdns::toString(v6(0xfd, 0x26, 0x7e))),
      QStringLiteral("fd26:0:0:0:0:0:0:7e")
  );
}

QTEST_MAIN(MdnsNameTests)
