/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "OSXCursorCaptureTests.h"

#include "platform/OSXCursorCapture.h"

namespace {

//! Records the system calls of a capture, with a clock that moves only when a test moves it
class FakeSystem
{
public:
  OSXCursorCapture::System system()
  {
    OSXCursorCapture::System system;
    system.isCursorVisible = [this] {
      calls << QStringLiteral("visible?");
      return visible;
    };
    system.showCursor = [this] { calls << QStringLiteral("show"); };
    system.hideCursor = [this] { calls << QStringLiteral("hide"); };
    system.associateMouse = [this](bool associate) {
      calls << (associate ? QStringLiteral("associate") : QStringLiteral("dissociate"));
    };
    system.now = [this] { return now; };
    return system;
  }

  void waitForVisibilityCheck()
  {
    now += OSXCursorCapture::visibilityCheckInterval;
  }

  bool visible = false;
  OSXCursorCapture::Clock::time_point now;
  QStringList calls;
};

} // namespace

void OSXCursorCaptureTests::initTestCase()
{
  m_arch.init();
  m_log.setFilter(LogLevel::Level::Verbose);
}

void OSXCursorCaptureTests::check_visibleCursor_showsThenHides()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});
  fake.visible = true;
  fake.waitForVisibilityCheck();

  capture.check({1511, 491});

  // the show keeps the hide count at one, so the single show in enter() still makes the cursor visible
  QCOMPARE(fake.calls, QStringList({QStringLiteral("visible?"), QStringLiteral("show"), QStringLiteral("hide")}));
}

void OSXCursorCaptureTests::check_hiddenCursor_changesNothing()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});
  fake.waitForVisibilityCheck();

  capture.check({1511, 491});

  QCOMPARE(fake.calls, QStringList({QStringLiteral("visible?")}));
}

void OSXCursorCaptureTests::check_soonAfterLastCheck_doesNotAskAgain()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});

  capture.check({1511, 491});
  fake.waitForVisibilityCheck();
  capture.check({1511, 491});
  capture.check({1511, 491});

  QCOMPARE(fake.calls, QStringList({QStringLiteral("visible?")}));
}

void OSXCursorCaptureTests::check_movedCursor_freezesItWhereItIs()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});

  capture.check({1511, 530});
  capture.check({1511, 530});

  QCOMPARE(fake.calls, QStringList({QStringLiteral("dissociate")}));
}

void OSXCursorCaptureTests::check_subpointMove_isIgnored()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});

  capture.check({1511.5, 490.4});

  QVERIFY(fake.calls.isEmpty());
}

void OSXCursorCaptureTests::check_afterEnd_changesNothing()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  capture.begin({1511, 491});
  capture.end();
  fake.visible = true;
  fake.waitForVisibilityCheck();

  capture.check({800, 400});

  QVERIFY(fake.calls.isEmpty());
}

void OSXCursorCaptureTests::check_beforeBegin_changesNothing()
{
  FakeSystem fake;
  OSXCursorCapture capture(fake.system());
  fake.visible = true;
  fake.waitForVisibilityCheck();

  capture.check({800, 400});

  QVERIFY(fake.calls.isEmpty());
}

QTEST_MAIN(OSXCursorCaptureTests)
