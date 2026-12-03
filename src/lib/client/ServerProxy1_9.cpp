/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "client/ServerProxy1_9.h"

#include "deskflow/ProtocolTypes.h"
#include "deskflow/ProtocolUtil.h"

#include <cstring>

ServerProxy::ConnectionResult ServerProxy1_9::parseMessage(const uint8_t *code)
{
  if (std::memcmp(code, kMsgDTrackpadGesture, 4) != 0) {
    return ServerProxy1_8::parseMessage(code);
  }

  uint8_t action = 0;
  uint16_t steps = 0;
  if (!ProtocolUtil::readf(getStream(), kMsgDTrackpadGesture + 4, &action, &steps)) {
    return ConnectionResult::Unknown;
  }

  using deskflow::TrackpadGesture;
  const auto gesture = static_cast<TrackpadGesture>(action);
  const auto zoomSteps = static_cast<int16_t>(steps);
  if (gesture < TrackpadGesture::DesktopLeft || gesture > TrackpadGesture::HistoryForward) {
    return ConnectionResult::Unknown;
  }
  if (gesture == TrackpadGesture::Zoom) {
    if (zoomSteps == 0 || zoomSteps < -deskflow::kMaxTrackpadZoomSteps || zoomSteps > deskflow::kMaxTrackpadZoomSteps) {
      return ConnectionResult::Unknown;
    }
  } else if (zoomSteps != 0) {
    return ConnectionResult::Unknown;
  }

  trackpadGesture(gesture, zoomSteps);
  return ConnectionResult::Okay;
}
