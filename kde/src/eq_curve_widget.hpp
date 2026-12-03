// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file eq_curve_widget.hpp
 * @brief Custom QPainter 10-band equalizer curve widget for the KDE Plasma 6 UI.
 */

#pragma once

#include <QStringList>
#include <QWidget>
#include <array>

/** Renders the 10-band + preamp combined EQ response curve with smooth cubic Beziers. */
class EqCurveWidget : public QWidget {
    Q_OBJECT

public:
    /** Initializes default frequency axis labels and fixed-height expanding sizing. */
    explicit EqCurveWidget(QWidget* parent = nullptr);

    /** Stores new band gains, preamp offset, bypass state, theme polarity, and triggers repaint. */
    void updateCurve(const std::array<int, 10>& bandsDb,
                     int preampDb,
                     bool active,
                     bool darkMode,
                     const QStringList& bandLabels);

protected:
    /** Paints background, dB/frequency grid, shaded fill, spline stroke, and control nodes. */
    void paintEvent(QPaintEvent* event) override;

private:
    std::array<int, 10> bandsDb_{};
    int preampDb_ = 0;
    bool active_ = false;
    bool darkMode_ = true;
    QStringList bandLabels_;
};
