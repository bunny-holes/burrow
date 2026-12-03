/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <chrono>
#include <functional>
#include <mutex>

//! Keeps the cursor of a macOS server hidden and frozen while it is on a client
/*!
OSXComputer::leave() hides the cursor and uncouples it from the mouse, but macOS doesn't keep it that way. It
shows the cursor again when another app comes to the front or Mission Control opens, and it can couple the cursor
to the mouse again. check() undoes both for as long as the capture lasts.
*/
class OSXCursorCapture
{
public:
  using Clock = std::chrono::steady_clock;

  //! A cursor position in global display coordinates
  struct Point
  {
    double x = 0.0;
    double y = 0.0;
  };

  //! The system calls that the capture makes, so that tests can replace them
  struct System
  {
    std::function<bool()> isCursorVisible;
    std::function<void()> showCursor;
    std::function<void()> hideCursor;
    std::function<void(bool)> associateMouse;
    std::function<Clock::time_point()> now = [] { return Clock::now(); };
  };

  //! check() asks whether the cursor is visible at most this often
  static constexpr auto visibilityCheckInterval = std::chrono::milliseconds(50);

  explicit OSXCursorCapture(System system);

  //! Starts the capture of a cursor that was just hidden and frozen at \p cursor
  void begin(Point cursor);

  //! Ends the capture, before the cursor is shown and coupled to the mouse again
  /*!
  Waits for a check() on another thread to finish, so that it can't hide the cursor after this returns.
  */
  void end();

  //! Hides and freezes the cursor again if it became visible or moved away from where it was frozen
  /*!
  \p cursor is where the cursor is now. Returns at once when another thread is using the capture, so that an
  event tap never waits here; the next call checks again.
  */
  void check(Point cursor);

private:
  System m_system;
  std::mutex m_mutex;
  bool m_active = false;
  Point m_cursor;
  Clock::time_point m_lastVisibilityCheck;
  bool m_reportedShown = false;
};
