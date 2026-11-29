#include <QApplication>
#include <QIcon>
#include <QJsonArray>
#include <QJsonObject>
#include <QString>
#include <iostream>

#include "core_bridge.hpp"
#include "main_window.hpp"

namespace {

int runHeadlessCheck(
    const QString& preferredCard,
    bool forceDemo,
    const QString& demoModel,
    const QString& langArg) {
    CoreBridge core(preferredCard, forceDemo, demoModel);
    QJsonObject stateObj = core.statePayload().value(QStringLiteral("state")).toObject();

    const QString label = stateObj.value(QStringLiteral("backend_label")).toString();
    const QString modelTitle = stateObj.value(QStringLiteral("model_title")).toString();
    const bool isDemo = stateObj.value(QStringLiteral("is_demo")).toBool();
    std::cout << "Backend: " << label.toStdString()
              << " [" << modelTitle.toStdString() << "]"
              << " (demo=" << (isDemo ? "true" : "false") << ")\n";

    QJsonArray diags = core.diagnostics(langArg);
    for (const QJsonValue& val : diags) {
        QJsonObject item = val.toObject();
        QString status = item.value(QStringLiteral("status")).toString();
        QString tag = QStringLiteral("INFO");
        if (status == QLatin1String("Ok")) tag = QStringLiteral("OK");
        else if (status == QLatin1String("Warning")) tag = QStringLiteral("WARN");
        else if (status == QLatin1String("Error")) tag = QStringLiteral("ERR");

        std::cout << "[" << tag.toStdString() << "] "
                  << item.value(QStringLiteral("title")).toString().toStdString() << ": "
                  << item.value(QStringLiteral("detail")).toString().toStdString() << "\n";
    }

    QJsonArray profs = core.profiles(langArg);
    std::cout << "Loaded " << profs.size() << " SBX profiles.\n";

    if (isDemo) {
        OpOutcome r1 = core.applyOp(QStringLiteral("OutputTarget"), 1);
        OpOutcome r2 = core.applyOp(QStringLiteral("DirectMode"), true);
        if (!r1.ok || !r2.ok) {
            std::cerr << "Demo self-check op failed\n";
            return 1;
        }
        QJsonObject after = core.statePayload().value(QStringLiteral("state")).toObject();
        if (!after.value(QStringLiteral("direct_mode")).toBool() ||
            after.value(QStringLiteral("out_fx_enabled")).toBool()) {
            std::cerr << "Demo direct mode assertion failed\n";
            return 1;
        }
        QJsonObject caps = after.value(QStringLiteral("caps")).toObject();
        if (caps.value(QStringLiteral("has_led_strip")).toBool()) {
            if (!core.applyLedRgb(0, 229, 255).ok ||
                !core.applyOp(QStringLiteral("LedStripCount"), 24).ok) {
                std::cerr << "Demo LED self-check op failed\n";
                return 1;
            }
        }
    }
    return 0;
}

}  // namespace

int main(int argc, char* argv[]) {
    QString preferredCard;
    bool forceDemo = false;
    QString demoModel = QStringLiteral("ae7");
    bool headlessCheck = false;
    QString forcedLang;

    for (int i = 1; i < argc; ++i) {
        QString arg = QString::fromLocal8Bit(argv[i]);
        if (arg == QLatin1String("--demo")) {
            forceDemo = true;
        } else if (arg == QLatin1String("--demo-model") && i + 1 < argc) {
            QString m = QString::fromLocal8Bit(argv[++i]).trimmed().toLower();
            if (m == QLatin1String("ae7") || m == QLatin1String("ae-7") ||
                m == QLatin1String("ae5") || m == QLatin1String("ae-5") ||
                m == QLatin1String("ae5plus") || m == QLatin1String("ae5-plus") ||
                m == QLatin1String("ae-5-plus") ||
                m == QLatin1String("sbz") || m == QLatin1String("z") ||
                m == QLatin1String("z-se") || m == QLatin1String("zse") ||
                m == QLatin1String("generic") || m == QLatin1String("ca0132")) {
                demoModel = m;
                forceDemo = true;
            } else {
                std::cerr << "Unknown --demo-model '" << m.toStdString()
                          << "' (expected: ae7, ae5, sbz)\n";
                return 2;
            }
        } else if (arg == QLatin1String("--check")) {
            headlessCheck = true;
        } else if (arg == QLatin1String("--card") && i + 1 < argc) {
            preferredCard = QString::fromLocal8Bit(argv[++i]);
        } else if (arg == QLatin1String("--lang") && i + 1 < argc) {
            QString l = QString::fromLocal8Bit(argv[++i]).toLower();
            if (l == QLatin1String("ru") || l == QLatin1String("en")) {
                forcedLang = l;
            }
        } else if (arg == QLatin1String("--help") || arg == QLatin1String("-h")) {
            std::cout
                << "sbx-command-kde — Sound Blaster Command Control Center (Rust Core + Qt 6 / KDE Plasma 6)\n"
                << "Usage: sbx-command-kde [--card <id_or_name>] [--demo] [--demo-model ae7|ae5|sbz] [--check] [--lang en|ru]\n\n"
                << "Options:\n"
                << "  --card <id>           Target specific ALSA card index or name (e.g. Creative)\n"
                << "  --demo                Run with hardware simulator backend\n"
                << "  --demo-model <model>  Select simulated card profile: ae7, ae5, sbz (implies --demo)\n"
                << "  --check               Run CLI diagnostics + profile check and exit\n"
                << "  --lang en|ru          Override interface language\n";
            return 0;
        } else {
            std::cerr << "Unknown option: " << arg.toStdString() << "\n";
            return 2;
        }
    }

    if (headlessCheck) {
        return runHeadlessCheck(preferredCard, forceDemo, demoModel, forcedLang);
    }

    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("sbx-command-kde"));
    app.setDesktopFileName(QStringLiteral("sbx-command-kde"));
    app.setApplicationDisplayName(QStringLiteral("Sound Blaster Command"));
    app.setWindowIcon(QIcon::fromTheme(
        QStringLiteral("sbx-command-kde"),
        QIcon::fromTheme(QStringLiteral("audio-card"))));

    MainWindow win(preferredCard, forceDemo, demoModel, forcedLang);
    win.show();
    return app.exec();
}
