/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include <QTest>

class ServiceTxtTests : public QObject
{
  Q_OBJECT
private Q_SLOTS:
  void encodeLayout();
  void encodeEmpty();
  void encodeSkipsInvalid();
  void roundTrip();
  void parseRules();
  void parseTruncated();
  void serviceInfoRoundTrip();
  void serviceInfoBadFingerprint();
  void truncateName();
  void unescapeLabel();
};
