/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "platform/OSXTrackpad.h"

#include "base/IEventQueue.h"
#include "base/Log.h"
#include "deskflow/TrackpadInput.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <dlfcn.h>

// MultitouchSupport's contact record is private. Only the tracked identity,
// contact state, and normalized position are needed to forward the input.
struct OSXTrackpad::Contact
{
  int32_t frame;
  double timestamp;
  int32_t id;
  int32_t state;
  int32_t finger;
  int32_t hand;
  float x;
  float y;
  uint8_t remainingFields[56];
};

static int64_t monotonicMs()
{
  return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch())
      .count();
}

OSXTrackpad::OSXTrackpad(IEventQueue *events, void *target) : m_events(events), m_target(target)
{
}

OSXTrackpad::~OSXTrackpad()
{
  stop();
}

bool OSXTrackpad::start()
{
  static_assert(sizeof(Contact) == 96);
  m_library = dlopen("/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport", RTLD_NOW);
  if (!m_library) {
    return false;
  }

  const auto create = reinterpret_cast<Device (*)()>(dlsym(m_library, "MTDeviceCreateDefault"));
  const auto release = reinterpret_cast<void (*)(Device)>(dlsym(m_library, "MTDeviceRelease"));
  const auto dimensions =
      reinterpret_cast<int32_t (*)(Device, int32_t *, int32_t *)>(dlsym(m_library, "MTDeviceGetSensorSurfaceDimensions")
      );
  const auto registerFrame =
      reinterpret_cast<void (*)(Device, Callback, void *)>(dlsym(m_library, "MTRegisterContactFrameCallbackWithRefcon")
      );
  const auto unregisterFrame =
      reinterpret_cast<void (*)(Device, Callback)>(dlsym(m_library, "MTUnregisterContactFrameCallback"));
  const auto startDevice = reinterpret_cast<int32_t (*)(Device, int)>(dlsym(m_library, "MTDeviceStart"));
  const auto stopDevice = reinterpret_cast<int32_t (*)(Device)>(dlsym(m_library, "MTDeviceStop"));

  if (!create || !release || !dimensions || !registerFrame || !unregisterFrame || !startDevice || !stopDevice) {
    stop();
    return false;
  }

  const auto device = create();
  if (!device) {
    stop();
    return false;
  }
  int32_t width = 0;
  int32_t height = 0;
  if (dimensions(device, &width, &height) != 0 || width <= 0 || width > UINT16_MAX || height <= 0 ||
      height > UINT16_MAX) {
    release(device);
    stop();
    return false;
  }
  m_width = static_cast<uint16_t>(width);
  m_height = static_cast<uint16_t>(height);
  registerFrame(device, handleFrame, this);
  if (startDevice(device, 0) != 0) {
    unregisterFrame(device, handleFrame);
    release(device);
    stop();
    return false;
  }
  m_device = device;
  LOG_DEBUG("opened native trackpad with surface %u x %u", m_width, m_height);
  return true;
}

bool OSXTrackpad::setCapture(std::optional<uint32_t> sequence)
{
  if (sequence && !m_device && !start()) {
    return false;
  }
  std::scoped_lock lock(m_frameMutex);
  m_hasContacts = false;
  m_lastMultitouchMs = 0;
  m_captureSequence = sequence && m_device ? static_cast<int64_t>(*sequence) : -1;
  return m_captureSequence >= 0;
}

void OSXTrackpad::stop()
{
  setCapture(std::nullopt);
  if (m_device) {
    const auto unregisterFrame =
        reinterpret_cast<void (*)(Device, Callback)>(dlsym(m_library, "MTUnregisterContactFrameCallback"));
    const auto stopDevice = reinterpret_cast<int32_t (*)(Device)>(dlsym(m_library, "MTDeviceStop"));
    const auto release = reinterpret_cast<void (*)(Device)>(dlsym(m_library, "MTDeviceRelease"));
    unregisterFrame(m_device, handleFrame);
    stopDevice(m_device);
    release(m_device);
    m_device = nullptr;
  }
  if (m_library) {
    dlclose(m_library);
    m_library = nullptr;
  }
}

int OSXTrackpad::handleFrame(Device, const Contact *contacts, size_t count, double time, size_t, void *context)
{
  static_cast<OSXTrackpad *>(context)->sendFrame(contacts, count, time);
  return 0;
}

void OSXTrackpad::sendFrame(const Contact *contacts, size_t count, double time)
{
  if (m_captureSequence < 0) {
    return;
  }
  std::scoped_lock lock(m_frameMutex);
  const auto sequence = m_captureSequence.load();
  if (sequence < 0 || count > 32 || !std::isfinite(time) || time < 0.0) {
    return;
  }
  deskflow::TrackpadFrame frame{m_width, m_height, static_cast<uint32_t>(static_cast<uint64_t>(time * 1000.0))};
  for (size_t i = 0; i < count && frame.count < frame.maxContacts; ++i) {
    const auto &contact = contacts[i];
    if ((contact.state == 3 || contact.state == 4) && std::isfinite(contact.x) && std::isfinite(contact.y) &&
        contact.id >= 0 && contact.id <= UINT16_MAX) {
      frame.contacts[frame.count++] = {
          static_cast<uint16_t>(contact.id),
          static_cast<uint16_t>(std::lround(std::clamp(contact.x, 0.0f, 1.0f) * m_width)),
          static_cast<uint16_t>(std::lround((1.0f - std::clamp(contact.y, 0.0f, 1.0f)) * m_height))
      };
    }
  }
  if (frame.count >= 2) {
    m_lastMultitouchMs = monotonicMs();
  }
  if (frame.count != 0 || m_hasContacts) {
    m_hasContacts = frame.count != 0;
    m_events->addEvent(Event(
        EventTypes::PrimaryComputerTrackpadFrame, m_target,
        new deskflow::TrackpadFrameInput(static_cast<uint32_t>(sequence), frame)
    ));
  }
}

bool OSXTrackpad::consumesScroll(CGEventRef event)
{
  const auto sequence = m_captureSequence.load();
  if (sequence < 0 || CGEventGetIntegerValueField(event, kCGScrollWheelEventIsContinuous) == 0) {
    return false;
  }
  if (m_scrollSequence != sequence) {
    m_scrollSequence = sequence;
    m_consumingScroll = false;
  }

  const auto phase = CGEventGetIntegerValueField(event, kCGScrollWheelEventScrollPhase);
  const auto momentum = CGEventGetIntegerValueField(event, kCGScrollWheelEventMomentumPhase);
  const bool recentContacts = monotonicMs() - m_lastMultitouchMs.load() < 100;
  // CoreGraphics phase 1 begins a new touch-driven scroll. Phase 2 is a
  // continuation, including cases where the first event preceded its contacts.
  if (phase == 1 || (phase == 2 && recentContacts)) {
    m_consumingScroll = recentContacts;
  }
  const bool consumed = m_consumingScroll && (phase != 0 || momentum != 0);
  if (momentum == 3) {
    m_consumingScroll = false;
  }
  return consumed;
}
