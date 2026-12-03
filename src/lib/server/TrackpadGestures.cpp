/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "server/TrackpadGestures.h"

#include "server/BaseClientProxy.h"

#include <algorithm>
#include <cmath>

namespace deskflow::server {

void TrackpadGestures::handleGesture(const TrackpadGestureInput &input, BaseClientProxy &client)
{
  using enum TrackpadPhase;
  if (input.kind == TrackpadGestureInput::Kind::Magnify) {
    handleMagnification(input, client);
    return;
  }

  if (input.phase == Began) {
    m_swipingDesktop = true;
  } else if (input.phase == Cancelled) {
    m_swipingDesktop = false;
  } else if (input.phase == Ended && m_swipingDesktop) {
    m_swipingDesktop = false;
    if (input.kind == TrackpadGestureInput::Kind::HorizontalSwipe && input.amount != 0.0) {
      client.trackpadGesture(input.amount > 0.0 ? TrackpadGesture::DesktopLeft : TrackpadGesture::DesktopRight, 0);
    } else if (input.kind == TrackpadGestureInput::Kind::VerticalSwipe && input.amount < 0.0) {
      client.trackpadGesture(TrackpadGesture::TaskView, 0);
    }
  }
}

void TrackpadGestures::handleMagnification(const TrackpadGestureInput &input, BaseClientProxy &client)
{
  using enum TrackpadPhase;
  if (input.phase == Began) {
    m_magnifying = true;
    m_magnification = 0.0;
  } else if (input.phase == Cancelled) {
    m_magnifying = false;
  }
  if (!m_magnifying) {
    return;
  }

  // Retain fractional motion between trackpad frames to produce whole wheel detents.
  constexpr double magnificationPerDetent = 0.08;
  m_magnification += std::clamp(input.amount, -1.0, 1.0);
  const auto steps = static_cast<int16_t>(m_magnification / magnificationPerDetent);
  if (steps != 0) {
    client.trackpadGesture(TrackpadGesture::Zoom, steps);
    m_magnification -= steps * magnificationPerDetent;
  }
  if (input.phase == Ended) {
    m_magnifying = false;
  }
}

void TrackpadGestures::handleScroll(const TrackpadScrollInput &input, BaseClientProxy &client)
{
  using enum TrackpadPhase;
  using namespace std::chrono_literals;

  if (input.phase == Began) {
    flushScroll(client);
    m_scrollMode = ScrollMode::Pending;
    m_scrollStart = input.time;
    m_scrollX = 0;
    m_scrollYDistance = 0;
  }
  if (m_scrollMode != ScrollMode::Pending || input.phase == Momentum) {
    if (input.phase != Momentum || m_scrollMode != ScrollMode::History) {
      client.mouseWheel(input.wheel.x, input.wheel.y);
    }
    return;
  }

  m_pendingWheel.push_back(input.wheel);
  m_scrollX += input.horizontal;
  m_scrollYDistance += std::abs(static_cast<int64_t>(input.vertical));

  const auto horizontal = std::abs(m_scrollX);
  const bool fastEnough = input.time - m_scrollStart <= 500ms;
  const bool mostlyVertical = m_scrollYDistance >= 8 && m_scrollYDistance >= 2 * horizontal;

  // A short, largely horizontal touch scroll is a history swipe. Slow and
  // diagonal movement is replayed as the original wheel input.
  if (input.phase == Ended && fastEnough && horizontal >= 80 && horizontal >= 2 * m_scrollYDistance) {
    client.trackpadGesture(m_scrollX > 0 ? TrackpadGesture::HistoryBack : TrackpadGesture::HistoryForward, 0);
    m_pendingWheel.clear();
    m_scrollMode = ScrollMode::History;
  } else if (input.phase == Ended || input.phase == Cancelled || !fastEnough || mostlyVertical) {
    flushScroll(client);
  }
}

void TrackpadGestures::flushScroll(BaseClientProxy &client)
{
  for (const auto &delta : m_pendingWheel) {
    client.mouseWheel(delta.x, delta.y);
  }
  m_pendingWheel.clear();
  m_scrollMode = ScrollMode::Forward;
}

} // namespace deskflow::server
