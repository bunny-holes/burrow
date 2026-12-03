/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "arch/Arch.h"
#include "base/Log.h"

#include <QTest>

class OSXCursorCaptureTests : public QObject
{
  Q_OBJECT
private Q_SLOTS:
  void initTestCase();
  void check_visibleCursor_showsThenHides();
  void check_hiddenCursor_changesNothing();
  void check_soonAfterLastCheck_doesNotAskAgain();
  void check_movedCursor_freezesItWhereItIs();
  void check_subpointMove_isIgnored();
  void check_afterEnd_changesNothing();
  void check_beforeBegin_changesNothing();

private:
  Arch m_arch;
  Log m_log;
};
