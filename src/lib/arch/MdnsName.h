/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <array>
#include <string>
#include <string_view>
#include <vector>

namespace deskflow::arch::mdns {

//! An IP address from an mDNS answer: 4 bytes for IPv4, 16 for IPv6, in network order.
struct Address
{
  bool ipv6 = false;
  std::array<unsigned char, 16> bytes = {};

  static Address fromIpv4(const unsigned char (&octets)[4]);
  static Address fromIpv6(const unsigned char (&octets)[16]);

  bool operator==(const Address &other) const = default;
};

/**
 * @brief true for names in the mDNS ".local" domain, such as "office-mac.local" or "Office-Mac.LOCAL.".
 * "local" alone and names that merely contain ".local" in the middle are not mDNS names.
 */
bool isLocalName(std::string_view name);

//! DNS name equality: ASCII case-insensitive, ignoring one trailing dot on either side.
bool sameName(std::string_view a, std::string_view b);

/**
 * @brief Order mDNS answers for connecting: IPv4 first, then IPv6, in answer order, without duplicates.
 * IPv6 link-local addresses (fe80::/10) are dropped, because mDNS answers carry no scope id for them.
 */
std::vector<Address> orderForConnect(const std::vector<Address> &addresses);

//! "10.0.0.1" or "fd00::1", for logging.
std::string toString(const Address &address);

} // namespace deskflow::arch::mdns
