/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "server/ClientProxy1_10.h"

#include "deskflow/ProtocolTypes.h"
#include "deskflow/ProtocolUtil.h"

bool ClientProxy1_10::supportsTrackpadFrames() const
{
  return true;
}

void ClientProxy1_10::trackpadFrame(const deskflow::TrackpadFrame &frame)
{
  std::vector<uint16_t> contacts;
  contacts.reserve(frame.count * 3);
  for (const auto &contact : frame.activeContacts()) {
    contacts.insert(contacts.end(), {contact.id, contact.x, contact.y});
  }
  ProtocolUtil::writef(
      getStream(), kMsgDTrackpadFrame, static_cast<uint32_t>(frame.width), static_cast<uint32_t>(frame.height),
      frame.timeMs, &contacts
  );
}
