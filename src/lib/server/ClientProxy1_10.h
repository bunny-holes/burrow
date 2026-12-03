/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "server/ClientProxy1_9.h"

class ClientProxy1_10 : public ClientProxy1_9
{
public:
  using ClientProxy1_9::ClientProxy1_9;

  bool supportsTrackpadFrames() const override;
  void trackpadFrame(const deskflow::TrackpadFrame &frame) override;
};
