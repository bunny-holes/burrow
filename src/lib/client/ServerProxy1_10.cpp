/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "client/ServerProxy1_10.h"

#include "deskflow/ProtocolTypes.h"
#include "deskflow/ProtocolUtil.h"
#include "io/IStream.h"

#include <algorithm>
#include <cstring>

ServerProxy::ConnectionResult ServerProxy1_10::parseMessage(const uint8_t *code)
{
  if (std::memcmp(code, kMsgDTrackpadFrame, 4) != 0) {
    return ServerProxy1_9::parseMessage(code);
  }

  using deskflow::TrackpadFrame;
  auto *stream = getStream();
  constexpr uint32_t headerSize = 12;
  constexpr uint32_t contactSize = 6;
  const auto size = stream->getSize();
  if (size < headerSize || size > headerSize + TrackpadFrame::maxContacts * contactSize) {
    return ConnectionResult::Unknown;
  }

  TrackpadFrame frame{};
  uint32_t valueCount = 0;
  if (!ProtocolUtil::readf(stream, "%2i%2i%4i%4i", &frame.width, &frame.height, &frame.timeMs, &valueCount) ||
      valueCount % 3 != 0 || valueCount / 3 > TrackpadFrame::maxContacts || frame.width == 0 || frame.height == 0 ||
      size != headerSize + valueCount / 3 * contactSize) {
    return ConnectionResult::Unknown;
  }

  for (uint32_t i = 0; i < valueCount / 3; ++i) {
    deskflow::TrackpadContact contact{};
    if (!ProtocolUtil::readf(stream, "%2i%2i%2i", &contact.id, &contact.x, &contact.y) || contact.x > frame.width ||
        contact.y > frame.height ||
        std::ranges::find(frame.activeContacts(), contact.id, &deskflow::TrackpadContact::id) !=
            frame.activeContacts().end()) {
      return ConnectionResult::Unknown;
    }
    frame.contacts[frame.count++] = contact;
  }

  trackpadFrame(frame);
  return ConnectionResult::Okay;
}
