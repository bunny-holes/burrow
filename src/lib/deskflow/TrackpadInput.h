/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "base/Event.h"
#include "common/Coordinate.h"
#include "deskflow/TrackpadFrame.h"

#include <chrono>

namespace deskflow {

enum class TrackpadPhase
{
  Began,
  Changed,
  Ended,
  Cancelled,
  Momentum
};

struct TrackpadGestureInput final : EventData
{
  enum class Kind
  {
    HorizontalSwipe,
    VerticalSwipe,
    Magnify
  };

  TrackpadGestureInput(Kind kind, TrackpadPhase phase, double amount) : kind(kind), phase(phase), amount(amount)
  {
  }

  Kind kind;
  TrackpadPhase phase;
  double amount;
};

struct TrackpadScrollInput final : EventData
{
  TrackpadScrollInput(TrackpadPhase phase, ScrollDelta wheel, int32_t horizontal, int32_t vertical)
      : phase(phase),
        wheel(wheel),
        horizontal(horizontal),
        vertical(vertical),
        time(std::chrono::steady_clock::now())
  {
  }

  TrackpadPhase phase;
  ScrollDelta wheel;
  int32_t horizontal;
  int32_t vertical;
  std::chrono::steady_clock::time_point time;
};

struct TrackpadFrameInput final : EventData
{
  TrackpadFrameInput(uint32_t sequence, const TrackpadFrame &frame) : sequence(sequence), frame(frame)
  {
  }

  uint32_t sequence;
  TrackpadFrame frame;
};

} // namespace deskflow
