/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "server/ClientProxy1_9.h"

#include "deskflow/ProtocolTypes.h"
#include "deskflow/ProtocolUtil.h"

bool ClientProxy1_9::supportsTrackpadGestures() const
{
  return true;
}

void ClientProxy1_9::trackpadGesture(deskflow::TrackpadGesture gesture, int16_t zoomSteps)
{
  ProtocolUtil::writef(
      getStream(), kMsgDTrackpadGesture, static_cast<uint32_t>(gesture),
      static_cast<uint32_t>(static_cast<uint16_t>(zoomSteps))
  );
}
