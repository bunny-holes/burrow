/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "client/ServerProxy1_9.h"

class ServerProxy1_10 : public ServerProxy1_9
{
public:
  using ServerProxy1_9::ServerProxy1_9;

protected:
  ConnectionResult parseMessage(const uint8_t *code) override;
};
