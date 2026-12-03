/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <QByteArray>
#include <QMap>
#include <QString>

namespace deskflow::gui::discovery {

//! DNS-SD service type that Burrow computers advertise and browse for.
inline const auto kServiceType = QStringLiteral("_burrow._tcp");

//! Version of the TXT record layout below (the "txtvers" key).
inline const auto kTxtVersion = QStringLiteral("1");

//! TXT record keys.
namespace TxtKey {
inline const auto Version = QStringLiteral("txtvers");
inline const auto Name = QStringLiteral("name");
inline const auto Mode = QStringLiteral("mode");
inline const auto Protocol = QStringLiteral("proto");
inline const auto Fingerprint = QStringLiteral("fp");
} // namespace TxtKey

namespace TxtMode {
inline const auto Server = QStringLiteral("server");
inline const auto Client = QStringLiteral("client");
} // namespace TxtMode

//! TXT record as key/value pairs; keys are lower case.
using TxtMap = QMap<QString, QString>;

/**
 * @brief Encode key/value pairs as DNS TXT record data (RFC 6763 section 6).
 * Each pair becomes one length-prefixed "key=value" string. Pairs with an invalid key
 * (empty, containing '=' or non-printable ASCII) or longer than 255 bytes are skipped.
 * An empty map encodes as a single empty string, as RFC 6763 requires.
 */
QByteArray encodeTxt(const TxtMap &txt);

/**
 * @brief Parse DNS TXT record data into key/value pairs.
 * Keys are folded to lower case; when a key repeats, the first one wins.
 * A key without '=' gets an empty value. Truncated data is parsed up to the last complete string.
 */
TxtMap parseTxt(const QByteArray &data);

/**
 * @brief Return name shortened to fit one DNS label (63 bytes of UTF-8) without splitting a character.
 */
QString truncateInstanceName(const QString &name);

/**
 * @brief Turn an escaped DNS name label ("My\\.Mac\\032Pro") back into text ("My.Mac Pro").
 */
QString unescapeDnsLabel(const QString &label);

/**
 * @brief The information a Burrow computer publishes in its TXT record.
 */
struct ServiceInfo
{
  QString name;
  QString mode;
  QString protocol;
  //! SHA-256 of the TLS certificate; empty when TLS is off.
  QByteArray fingerprint;

  TxtMap toTxt() const;
  static ServiceInfo fromTxt(const TxtMap &txt);

  bool operator==(const ServiceInfo &other) const = default;
};

} // namespace deskflow::gui::discovery
