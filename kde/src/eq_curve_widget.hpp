#pragma once

#include <QStringList>
#include <QWidget>
#include <array>

class EqCurveWidget : public QWidget {
    Q_OBJECT

public:
    explicit EqCurveWidget(QWidget* parent = nullptr);

    void updateCurve(const std::array<int, 10>& bandsDb,
                     int preampDb,
                     bool active,
                     bool darkMode,
                     const QStringList& bandLabels);

protected:
    void paintEvent(QPaintEvent* event) override;

private:
    std::array<int, 10> bandsDb_{};
    int preampDb_ = 0;
    bool active_ = false;
    bool darkMode_ = true;
    QStringList bandLabels_;
};
