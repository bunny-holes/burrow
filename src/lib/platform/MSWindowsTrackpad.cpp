/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "platform/MSWindowsTrackpad.h"

#include "base/Log.h"

#include <algorithm>

namespace {

// Resolve CreateSyntheticPointerDevice2 at runtime so the Windows client
// still loads with SDKs and Windows builds that predate this entry point.
struct SyntheticDeviceParameters
{
  POINTER_INPUT_TYPE pointerType;
  ULONG maxCount;
  POINTER_FEEDBACK_MODE feedbackMode;
  HMONITOR monitor;
  ULONG width;
  ULONG height;
  ULONG options;
};

constexpr ULONG kPhysicalSize = 0x1;
constexpr ULONG kGestureOnly = 0x2;

HSYNTHETICPOINTERDEVICE createTrackpad(uint16_t width, uint16_t height)
{
  using CreateDevice = HSYNTHETICPOINTERDEVICE(WINAPI *)(const SyntheticDeviceParameters *);
  static const auto createDevice =
      reinterpret_cast<CreateDevice>(GetProcAddress(GetModuleHandleW(L"user32.dll"), "CreateSyntheticPointerDevice2"));
  if (!createDevice) {
    return nullptr;
  }
  const SyntheticDeviceParameters parameters{
      PT_TOUCHPAD, deskflow::TrackpadFrame::maxContacts, POINTER_FEEDBACK_NONE, nullptr, width,
      height,      kPhysicalSize | kGestureOnly
  };
  return createDevice(&parameters);
}

POINTER_TYPE_INFO pointerInfo(const deskflow::TrackpadContact &contact, DWORD time, bool active)
{
  POINTER_TYPE_INFO input{};
  input.type = PT_TOUCHPAD;
  auto &pointer = input.touchInfo.pointerInfo;
  pointer.pointerType = PT_TOUCHPAD;
  pointer.pointerId = contact.id;
  pointer.pointerFlags = POINTER_FLAG_CONFIDENCE;
  if (active) {
    pointer.pointerFlags |= POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
  }
  pointer.ptHimetricLocation = {contact.x, contact.y};
  pointer.dwTime = time;
  return input;
}

} // namespace

MSWindowsTrackpad::~MSWindowsTrackpad()
{
  reset();
}

bool MSWindowsTrackpad::isAvailable()
{
  if (const auto device = createTrackpad(10000, 6000)) {
    DestroySyntheticPointerDevice(device);
    return true;
  }
  return false;
}

void MSWindowsTrackpad::reset()
{
  if (m_device) {
    DestroySyntheticPointerDevice(m_device);
    m_device = nullptr;
  }
  m_previous = {};
  m_timeMs = 0;
}

void MSWindowsTrackpad::sendFrame(const deskflow::TrackpadFrame &frame)
{
  if (m_device && (frame.width != m_previous.width || frame.height != m_previous.height)) {
    reset();
  }
  const bool firstFrame = m_device == nullptr;
  if (!m_device) {
    if (frame.count == 0) {
      return;
    }
    m_device = createTrackpad(frame.width, frame.height);
    if (!m_device) {
      LOG_DEBUG("unable to create native touchpad, error=%lu", GetLastError());
      return;
    }
  }

  m_timeMs += m_timeMs == 0 ? 1 : std::clamp(frame.timeMs - m_previous.timeMs, 1u, 1000u);
  const auto current = frame.activeContacts();
  std::array<POINTER_TYPE_INFO, deskflow::TrackpadFrame::maxContacts * 2> inputs{};
  uint32_t count = 0;
  for (const auto &contact : m_previous.activeContacts()) {
    if (std::ranges::find(current, contact.id, &deskflow::TrackpadContact::id) == current.end()) {
      inputs[count++] = pointerInfo(contact, m_timeMs, false);
    }
  }
  if (count + frame.count > deskflow::TrackpadFrame::maxContacts) {
    // If enough fingers were replaced at once, release the old contacts
    // first to keep each input batch within the device's contact capacity.
    if (!InjectSyntheticPointerInput(m_device, inputs.data(), count)) {
      LOG_DEBUG("unable to release native touchpad contacts, error=%lu", GetLastError());
      reset();
      return;
    }
    ++m_timeMs;
    count = 0;
  }
  for (const auto &contact : current) {
    inputs[count++] = pointerInfo(contact, m_timeMs, true);
  }
  if (count != 0 && !InjectSyntheticPointerInput(m_device, inputs.data(), count)) {
    LOG_DEBUG("unable to inject native touchpad frame, error=%lu", GetLastError());
    reset();
    return;
  }
  if (firstFrame) {
    LOG_DEBUG("accepted native touchpad input on a %u x %u surface", frame.width, frame.height);
  }
  m_previous = frame;
}
