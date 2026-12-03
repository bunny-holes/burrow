/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include <QTest>

class DiscoveredServerListTests : public QObject
{
  Q_OBJECT
private Q_SLOTS:
  void addSorted();
  void updateInPlace();
  void dedupCaseInsensitive();
  void removeAcrossInterfaces();
  void removeUnknown();
  void clear();
  void fromResolved();
  void connectAddress();
};
