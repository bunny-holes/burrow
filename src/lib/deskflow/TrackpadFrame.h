/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Deskflow Developers
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <array>
#include <cstdint>
#include <span>

namespace deskflow {

struct TrackpadContact
{
  uint16_t id;
  uint16_t x;
  uint16_t y;
};

struct TrackpadFrame
{
  static constexpr uint8_t maxContacts = 5;

  // Surface dimensions and coordinates are in hundredths of a millimeter.
  uint16_t width;
  uint16_t height;
  uint32_t timeMs;
  uint8_t count = 0;
  std::array<TrackpadContact, maxContacts> contacts{};

  std::span<const TrackpadContact> activeContacts() const
  {
    return {contacts.data(), count};
  }
};

} // namespace deskflow
