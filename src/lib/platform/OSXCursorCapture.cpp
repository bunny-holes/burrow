/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "platform/OSXCursorCapture.h"

#include "base/Log.h"

#include <cmath>
#include <utility>

OSXCursorCapture::OSXCursorCapture(System system) : m_system(std::move(system))
{
}

void OSXCursorCapture::begin(Point cursor)
{
  std::scoped_lock lock(m_mutex);
  m_active = true;
  m_cursor = cursor;
  m_lastVisibilityCheck = m_system.now();
  m_reportedShown = false;
}

void OSXCursorCapture::end()
{
  std::scoped_lock lock(m_mutex);
  m_active = false;
}

void OSXCursorCapture::check(Point cursor)
{
  std::unique_lock lock(m_mutex, std::try_to_lock);
  if (!lock.owns_lock() || !m_active) {
    return;
  }

  if (std::abs(cursor.x - m_cursor.x) >= 1.0 || std::abs(cursor.y - m_cursor.y) >= 1.0) {
    // freeze it where it is now: a warp back would be added to the raw delta of the next mouse event
    LOG_DEBUG("cursor moved while on a client, freezing it at %.0f,%.0f", cursor.x, cursor.y);
    m_system.associateMouse(false);
    m_cursor = cursor;
  }

  const auto now = m_system.now();
  if (now - m_lastVisibilityCheck < visibilityCheckInterval) {
    return;
  }
  m_lastVisibilityCheck = now;

  if (!m_system.isCursorVisible()) {
    return;
  }

  if (m_reportedShown) {
    LOG_DEBUG("cursor was shown while on a client, hiding it again");
  } else {
    LOG_INFO("cursor was shown while on a client, hiding it again");
    m_reportedShown = true;
  }

  // show before hiding, so the hide count stays at one and the single show in enter() makes the cursor visible
  m_system.showCursor();
  m_system.hideCursor();
}
