/*
 * Burrow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2026 Burrow Devs
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#include "ServiceTxt.h"

#include <cctype>

namespace deskflow::gui::discovery {

namespace {

constexpr int kMaxTxtString = 255;
constexpr int kMaxLabel = 63;

bool isValidKey(const QString &key)
{
  if (key.isEmpty())
    return false;
  for (const auto c : key) {
    if (c.unicode() < 0x20 || c.unicode() > 0x7E || c == QLatin1Char('='))
      return false;
  }
  return true;
}

} // namespace

QByteArray encodeTxt(const TxtMap &txt)
{
  QByteArray out;
  for (auto it = txt.cbegin(); it != txt.cend(); ++it) {
    if (!isValidKey(it.key()))
      continue;
    const QByteArray entry = it.key().toLower().toLatin1() + '=' + it.value().toUtf8();
    if (entry.size() > kMaxTxtString)
      continue;
    out.append(static_cast<char>(entry.size()));
    out.append(entry);
  }
  if (out.isEmpty())
    out.append('\0');
  return out;
}

TxtMap parseTxt(const QByteArray &data)
{
  TxtMap txt;
  qsizetype pos = 0;
  while (pos < data.size()) {
    const auto length = static_cast<quint8>(data.at(pos));
    ++pos;
    if (pos + length > data.size())
      break;
    const QByteArray entry = data.mid(pos, length);
    pos += length;
    if (entry.isEmpty())
      continue;

    const auto equals = entry.indexOf('=');
    const QString key = QString::fromLatin1(equals < 0 ? entry : entry.left(equals)).toLower();
    if (key.isEmpty() || txt.contains(key))
      continue;
    txt.insert(key, equals < 0 ? QString() : QString::fromUtf8(entry.mid(equals + 1)));
  }
  return txt;
}

QString truncateInstanceName(const QString &name)
{
  QString result = name.trimmed();
  while (result.toUtf8().size() > kMaxLabel) {
    result.chop(1);
    if (!result.isEmpty() && result.back().isHighSurrogate())
      result.chop(1);
  }
  return result;
}

QString unescapeDnsLabel(const QString &label)
{
  QByteArray out;
  const QByteArray in = label.toUtf8();
  for (qsizetype i = 0; i < in.size(); ++i) {
    if (in.at(i) != '\\' || i + 1 >= in.size()) {
      out.append(in.at(i));
      continue;
    }
    if (i + 3 < in.size() && std::isdigit(static_cast<unsigned char>(in.at(i + 1))) &&
        std::isdigit(static_cast<unsigned char>(in.at(i + 2))) &&
        std::isdigit(static_cast<unsigned char>(in.at(i + 3)))) {
      const int value = (in.at(i + 1) - '0') * 100 + (in.at(i + 2) - '0') * 10 + (in.at(i + 3) - '0');
      if (value <= 255) {
        out.append(static_cast<char>(value));
        i += 3;
        continue;
      }
    }
    out.append(in.at(i + 1));
    ++i;
  }
  return QString::fromUtf8(out);
}

TxtMap ServiceInfo::toTxt() const
{
  TxtMap txt;
  txt.insert(TxtKey::Version, kTxtVersion);
  if (!name.isEmpty())
    txt.insert(TxtKey::Name, name);
  if (!mode.isEmpty())
    txt.insert(TxtKey::Mode, mode);
  if (!protocol.isEmpty())
    txt.insert(TxtKey::Protocol, protocol);
  if (!fingerprint.isEmpty())
    txt.insert(TxtKey::Fingerprint, QString::fromLatin1(fingerprint.toHex()));
  return txt;
}

ServiceInfo ServiceInfo::fromTxt(const TxtMap &txt)
{
  ServiceInfo info;
  info.name = txt.value(TxtKey::Name);
  info.mode = txt.value(TxtKey::Mode).toLower();
  info.protocol = txt.value(TxtKey::Protocol);

  // A SHA-256 fingerprint is 32 bytes; ignore anything else rather than show a wrong value.
  const auto fingerprint = QByteArray::fromHex(txt.value(TxtKey::Fingerprint).remove(QLatin1Char(':')).toLatin1());
  if (fingerprint.size() == 32)
    info.fingerprint = fingerprint;
  return info;
}

} // namespace deskflow::gui::discovery
