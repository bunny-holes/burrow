/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "deskflow/TrackpadInput.h"

#include <vector>

class BaseClientProxy;

namespace deskflow::server {

class TrackpadGestures
{
public:
  void handleGesture(const TrackpadGestureInput &input, BaseClientProxy &client);
  void handleScroll(const TrackpadScrollInput &input, BaseClientProxy &client);
  void flushScroll(BaseClientProxy &client);

private:
  void handleMagnification(const TrackpadGestureInput &input, BaseClientProxy &client);

  enum class ScrollMode
  {
    Forward,
    Pending,
    History
  };
  ScrollMode m_scrollMode = ScrollMode::Forward;
  std::chrono::steady_clock::time_point m_scrollStart;
  std::vector<ScrollDelta> m_pendingWheel;
  int64_t m_scrollX = 0;
  int64_t m_scrollYDistance = 0;

  bool m_swipingDesktop = false;
  bool m_magnifying = false;
  double m_magnification = 0.0;
};

} // namespace deskflow::server
