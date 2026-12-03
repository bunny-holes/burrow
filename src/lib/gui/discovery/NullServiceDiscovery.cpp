/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "ServiceDiscovery.h"

namespace deskflow::gui::discovery {

namespace {

//! Used where no DNS-SD backend exists yet (Linux until Avahi support lands).
class NullServiceDiscovery : public ServiceDiscovery
{
public:
  using ServiceDiscovery::ServiceDiscovery;

  bool isSupported() const override
  {
    return false;
  }
  void registerService(const ServiceRegistration &) override
  {
    // nothing to do
  }
  void unregisterService() override
  {
    // nothing to do
  }
  void startBrowsing() override
  {
    // nothing to do
  }
  void stopBrowsing() override
  {
    // nothing to do
  }
};

} // namespace

ServiceDiscovery *ServiceDiscovery::create(QObject *parent)
{
  return new NullServiceDiscovery(parent);
}

} // namespace deskflow::gui::discovery
