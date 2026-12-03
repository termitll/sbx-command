// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file eq_curve_widget.cpp
 * @brief QPainter implementation for `EqCurveWidget`.
 */

#include "eq_curve_widget.hpp"

#include <QColor>
#include <QPainter>
#include <QPainterPath>
#include <QPen>
#include <QPointF>
#include <algorithm>
#include <vector>

EqCurveWidget::EqCurveWidget(QWidget* parent) : QWidget(parent) {
    setMinimumHeight(210);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    bandLabels_ = {
        QStringLiteral("31 Hz"), QStringLiteral("62 Hz"), QStringLiteral("125 Hz"),
        QStringLiteral("250 Hz"), QStringLiteral("500 Hz"), QStringLiteral("1 kHz"),
        QStringLiteral("2 kHz"), QStringLiteral("4 kHz"), QStringLiteral("8 kHz"),
        QStringLiteral("16 kHz"),
    };
}

void EqCurveWidget::updateCurve(const std::array<int, 10>& bandsDb,
                                int preampDb,
                                bool active,
                                bool darkMode,
                                const QStringList& bandLabels) {
    bandsDb_ = bandsDb;
    preampDb_ = preampDb;
    active_ = active;
    darkMode_ = darkMode;
    if (bandLabels.size() == 10) {
        bandLabels_ = bandLabels;
    }
    update();
}

void EqCurveWidget::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing, true);

    const double w = width();
    const double h = height();
    const double padX = 42.0;
    const double padY = 22.0;
    const double plotW = std::max(40.0, w - padX * 2.0);
    const double plotH = std::max(40.0, h - padY * 2.0);

    const QColor bg = darkMode_ ? QColor(16, 19, 27) : QColor(246, 248, 252);
    const QColor border = darkMode_ ? QColor(56, 66, 92, 140) : QColor(194, 204, 224, 190);
    const QColor grid = darkMode_ ? QColor(90, 100, 128, 60) : QColor(140, 152, 178, 70);
    const QColor zeroLine = darkMode_ ? QColor(158, 171, 199, 145) : QColor(82, 97, 128, 130);
    const QColor textCol = darkMode_ ? QColor(184, 194, 219, 210) : QColor(71, 84, 112, 225);

    p.fillRect(rect(), bg);
    p.setPen(QPen(border, 1.0));
    p.drawRoundedRect(QRectF(0.5, 0.5, w - 1.0, h - 1.0), 8.0, 8.0);

    QFont font = p.font();
    font.setPointSizeF(8.5);
    p.setFont(font);

    const double dbLevels[5] = {24.0, 12.0, 0.0, -12.0, -24.0};
    for (double db : dbLevels) {
        double y = padY + ((24.0 - db) / 48.0) * plotH;
        p.setPen(QPen(db == 0.0 ? zeroLine : grid, db == 0.0 ? 1.2 : 1.0));
        p.drawLine(QPointF(padX, y), QPointF(padX + plotW, y));

        p.setPen(textCol);
        QString label = db > 0 ? QStringLiteral("+%1").arg(static_cast<int>(db))
                               : QString::number(static_cast<int>(db));
        p.drawText(QRectF(4.0, y - 8.0, padX - 8.0, 16.0),
                   Qt::AlignRight | Qt::AlignVCenter,
                   label);
    }

    for (int i = 0; i < 10; ++i) {
        double x = padX + (static_cast<double>(i) / 9.0) * plotW;
        p.setPen(QPen(grid, 1.0));
        p.drawLine(QPointF(x, padY), QPointF(x, padY + plotH));

        p.setPen(textCol);
        if (i < bandLabels_.size()) {
            p.drawText(QRectF(x - 22.0, h - 19.0, 44.0, 16.0),
                       Qt::AlignHCenter | Qt::AlignVCenter,
                       bandLabels_.at(i));
        }
    }

    // Combine band gain and EQ preamp and clamp to hardware's -24..=+24 dB envelope.
    std::vector<QPointF> pts;
    pts.reserve(10);
    for (int i = 0; i < 10; ++i) {
        int totalDb = std::clamp(bandsDb_[i] + preampDb_, -24, 24);
        double x = padX + (static_cast<double>(i) / 9.0) * plotW;
        double y = padY + ((24.0 - static_cast<double>(totalDb)) / 48.0) * plotH;
        pts.emplace_back(x, y);
    }

    const double zeroY = padY + 0.5 * plotH;
    // Use midpoint X control points so curve tangents stay horizontal through every band peak/trough.
    QPainterPath strokePath;
    strokePath.moveTo(pts.front());
    for (size_t i = 0; i + 1 < pts.size(); ++i) {
        double cx = (pts[i].x() + pts[i + 1].x()) * 0.5;
        strokePath.cubicTo(QPointF(cx, pts[i].y()), QPointF(cx, pts[i + 1].y()), pts[i + 1]);
    }

    QPainterPath fillPath = strokePath;
    fillPath.lineTo(pts.back().x(), zeroY);
    fillPath.lineTo(pts.front().x(), zeroY);
    fillPath.closeSubpath();

    QColor fillCol = active_ ? (darkMode_ ? QColor(235, 46, 64, 65) : QColor(214, 31, 46, 42))
                             : QColor(140, 148, 166, 36);
    p.fillPath(fillPath, fillCol);

    QColor strokeCol = active_ ? (darkMode_ ? QColor(245, 61, 77) : QColor(209, 28, 43))
                               : QColor(132, 140, 158);
    p.setPen(QPen(strokeCol, 2.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.drawPath(strokePath);

    QColor nodeCol = active_ ? (darkMode_ ? QColor(255, 97, 107) : QColor(217, 31, 46))
                             : QColor(153, 161, 178);
    for (const QPointF& pt : pts) {
        p.setPen(Qt::NoPen);
        p.setBrush(bg);
        p.drawEllipse(pt, 5.2, 5.2);
        p.setBrush(nodeCol);
        p.drawEllipse(pt, 3.8, 3.8);
    }
}
