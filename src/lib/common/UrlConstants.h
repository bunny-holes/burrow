/*
 * Deskflow -- mouse and keyboard sharing utility
 * SPDX-FileCopyrightText: (C) 2024 Synergy App Ltd
 * SPDX-License-Identifier: GPL-2.0-only WITH LicenseRef-OpenSSL-Exception
 */

#pragma once

#include <QString>

// important: this is used for settings paths on some platforms,
// and must not be a url. qt automatically converts this to reverse domain
// notation (rdn), e.g. io.github.bunny-holes
const auto kOrgDomain = QStringLiteral("bunny-holes.github.io");

const auto kUrlApp = QStringLiteral("https://github.com/bunny-holes/burrow");
const auto kUrlHelp = QStringLiteral("%1#readme").arg(kUrlApp);
const auto kUrlDownload = QStringLiteral("%1/releases").arg(kUrlApp);
const auto kUrlWiki = QStringLiteral("%1#readme").arg(kUrlApp);

// Burrow has no update server, so the update check stays off unless a URL is configured.
const auto kUrlUpdateCheck = QString();

#if defined(Q_OS_LINUX)
const auto kUrlGnomeTrayFix = QStringLiteral("https://extensions.gnome.org/extension/615/appindicator-support/");
#endif
