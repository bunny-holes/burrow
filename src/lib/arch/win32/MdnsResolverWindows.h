/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include "arch/MdnsName.h"

#include <string>
#include <vector>

namespace deskflow::arch::mdns {

/**
 * @brief Resolve a ".local" name with the Windows multicast DNS API (DnsStartMulticastQuery).
 *
 * getaddrinfo on Windows sends ".local" names to the unicast DNS servers unless the DNS cache happens
 * to hold the mDNS answer, so it fails for Burrow servers picked from the Nearby list. This asks the
 * mDNS responder directly. Returns the addresses in connect order (see orderForConnect), or nothing
 * when the API is missing (older Windows) or no answer arrives within about 1.5 s.
 */
std::vector<Address> resolveWithMulticastDns(const std::string &name);

} // namespace deskflow::arch::mdns
