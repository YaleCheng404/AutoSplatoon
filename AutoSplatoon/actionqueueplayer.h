#pragma once

#include "drawingplanner.h"

#include <QElapsedTimer>
#include <QObject>
#include <QTimer>

class ActionQueuePlayer : public QObject {
    Q_OBJECT

public:
    explicit ActionQueuePlayer(QObject* parent = nullptr);

    bool isRunning() const { return _running; }
    bool isPaused() const { return _paused; }
    int currentIndex() const { return _currentIndex; }

public slots:
    void start(const DrawPlan& plan);
    void pause();
    void resume();
    void stop();

signals:
    void sendAction(quint64 action);
    void progressChanged(int currentFrame, int totalFrames, int row, int column);
    void timingOverrun(int currentFrame, int lateByMs);
    void finished();
    void stopped();

private slots:
    void playNextFrame();

private:
    void enterPaused();
    void resetState();

    DrawPlan _plan;
    QTimer _timer;
    QElapsedTimer _elapsedTimer;
    int _currentIndex = 0;
    int _expectedNextTimeoutMs = 0;
    int _generation = 0;
    bool _running = false;
    bool _paused = false;
    bool _pauseRequested = false;
    bool _frameActive = false;
    bool _skipNextTimingCheck = false;
};
