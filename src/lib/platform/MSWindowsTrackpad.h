/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "deskflow/TrackpadFrame.h"

#include <Windows.h>

class MSWindowsTrackpad
{
public:
  MSWindowsTrackpad() = default;
  ~MSWindowsTrackpad();
  MSWindowsTrackpad(const MSWindowsTrackpad &) = delete;
  MSWindowsTrackpad &operator=(const MSWindowsTrackpad &) = delete;

  static bool isAvailable();
  void sendFrame(const deskflow::TrackpadFrame &frame);
  void reset();

private:
  HSYNTHETICPOINTERDEVICE m_device = nullptr;
  deskflow::TrackpadFrame m_previous{};
  uint32_t m_timeMs = 0;
};
