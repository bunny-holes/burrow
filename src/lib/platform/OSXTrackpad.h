/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "deskflow/TrackpadFrame.h"

#include <CoreGraphics/CoreGraphics.h>
#include <atomic>
#include <mutex>
#include <optional>

class IEventQueue;

class OSXTrackpad
{
public:
  OSXTrackpad(IEventQueue *events, void *target);
  ~OSXTrackpad();

  bool setCapture(std::optional<uint32_t> sequence);
  void stop();
  bool consumesScroll(CGEventRef event);

private:
  struct Contact;
  using Device = CFTypeRef;
  using Callback = int (*)(Device, const Contact *, size_t, double, size_t, void *);

  bool start();
  static int handleFrame(Device, const Contact *contacts, size_t count, double time, size_t frame, void *context);
  void sendFrame(const Contact *contacts, size_t count, double time);

  IEventQueue *m_events;
  void *m_target;
  void *m_library = nullptr;
  Device m_device = nullptr;
  uint16_t m_width = 0;
  uint16_t m_height = 0;

  std::mutex m_frameMutex;
  bool m_hasContacts = false;

  std::atomic<int64_t> m_captureSequence{-1};
  std::atomic<int64_t> m_lastMultitouchMs{0};
  int64_t m_scrollSequence = -1;
  bool m_consumingScroll = false;
};
