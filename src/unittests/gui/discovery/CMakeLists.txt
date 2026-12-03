# SPDX-FileCopyrightText: (C) 2026 Burrow Devs
# SPDX-License-Identifier: MIT

create_test(
  NAME ServiceTxtTests
  DEPENDS gui
  SOURCE ServiceTxtTests.cpp
  WORKING_DIRECTORY "${CMAKE_BINARY_DIR}/src/lib/gui"
)

create_test(
  NAME DiscoveredServerListTests
  DEPENDS gui
  SOURCE DiscoveredServerListTests.cpp
  WORKING_DIRECTORY "${CMAKE_BINARY_DIR}/src/lib/gui"
)

# Talks to the real mDNS responder, so it only does something when BURROW_LIVE_MDNS_TEST=1.
create_test(
  NAME ServiceDiscoveryLiveTests
  DEPENDS gui
  SOURCE ServiceDiscoveryLiveTests.cpp
  WORKING_DIRECTORY "${CMAKE_BINARY_DIR}/src/lib/gui"
)
