#include "actionqueueplayer.h"

ActionQueuePlayer::ActionQueuePlayer(QObject* parent) : QObject(parent)
{
    _timer.setSingleShot(true);
    _timer.setTimerType(Qt::PreciseTimer);
    connect(&_timer, &QTimer::timeout, this, &ActionQueuePlayer::playNextFrame);
}

void ActionQueuePlayer::start(const DrawPlan& plan)
{
    _timer.stop();
    ++_generation;
    resetState();
    _plan = plan;
    _running = true;
    _elapsedTimer.restart();
    playNextFrame();
}

void ActionQueuePlayer::pause()
{
    if (!_running || _paused) return;
    if (_frameActive) { _pauseRequested = true; return; }
    enterPaused();
}

void ActionQueuePlayer::resume()
{
    if (!_running || !_paused) return;
    _paused = false;
    _pauseRequested = false;
    _skipNextTimingCheck = true;
    _expectedNextTimeoutMs = 0;
    _elapsedTimer.restart();
    playNextFrame();
}

void ActionQueuePlayer::stop()
{
    const bool wasActive = _running || _paused || _timer.isActive();
    ++_generation;
    _timer.stop();
    resetState();
    emit sendAction(InputEmulator::NO_INPUT);
    if (wasActive) emit stopped();
}

void ActionQueuePlayer::playNextFrame()
{
    if (!_running || _paused) return;
    _frameActive = false;
    if (_currentIndex > 0) {
        if (_skipNextTimingCheck) {
            _skipNextTimingCheck = false;
        } else {
            const int actualElapsed = static_cast<int>(_elapsedTimer.elapsed());
            const int lateBy = actualElapsed - _expectedNextTimeoutMs;
            constexpr int overrunThresholdMs = 25;
            if (lateBy > overrunThresholdMs) {
                enterPaused();
                emit timingOverrun(_currentIndex, lateBy);
                return;
            }
            _expectedNextTimeoutMs = actualElapsed;
        }
    }
    if (_pauseRequested) {
        _pauseRequested = false;
        enterPaused();
        return;
    }
    if (_currentIndex >= _plan.frames.size()) {
        _running = false;
        emit sendAction(InputEmulator::NO_INPUT);
        emit finished();
        return;
    }
    const ActionFrame frame = _plan.frames.at(_currentIndex);
    const int generation = _generation;
    _frameActive = true;
    emit sendAction(frame.action);
    if (generation != _generation || !_running) return;
    emit progressChanged(_currentIndex + 1, _plan.frames.size(), frame.row, frame.column);
    if (generation != _generation || !_running) return;
    ++_currentIndex;
    const int durationMs = qMax(0, frame.durationMs);
    _expectedNextTimeoutMs += durationMs;
    _timer.start(durationMs);
}

void ActionQueuePlayer::enterPaused()
{
    _paused = true;
    _skipNextTimingCheck = true;
    emit sendAction(InputEmulator::NO_INPUT);
}

void ActionQueuePlayer::resetState()
{
    _plan = {};
    _currentIndex = 0;
    _expectedNextTimeoutMs = 0;
    _running = false;
    _paused = false;
    _pauseRequested = false;
    _frameActive = false;
    _skipNextTimingCheck = false;
}
