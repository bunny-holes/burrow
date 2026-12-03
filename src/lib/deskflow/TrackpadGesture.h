/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <cstdint>

namespace deskflow {

enum class TrackpadGesture : uint8_t
{
  DesktopLeft = 1,
  DesktopRight = 2,
  TaskView = 3,
  Zoom = 4,
  HistoryBack = 5,
  HistoryForward = 6,
};

inline constexpr int16_t kMaxTrackpadZoomSteps = 16;

} // namespace deskflow
