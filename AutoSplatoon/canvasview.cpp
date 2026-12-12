#include "canvasview.h"
#include "workbenchstyle.h"
#include <QPainter>
#include <QPainterPath>
#include <QWheelEvent>
#include <QMouseEvent>
#include <algorithm>

CanvasView::CanvasView(bool edit, QWidget* parent) : QGraphicsView(parent), editable(edit)
{
    setScene(&scene);
    scene.setSceneRect(0, 0, 320, 120);
    scene.setBackgroundBrush(Qt::white);
    setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    setAlignment(Qt::AlignCenter);
    setMinimumSize(240, 64);
    setRenderHint(QPainter::SmoothPixmapTransform, editable);
}
void CanvasView::drawBackground(QPainter* painter, const QRectF& rect)
{
    painter->fillRect(rect, palette().brush(QPalette::Mid));
    painter->fillRect(scene.sceneRect(), Qt::white);
}
void CanvasView::drawForeground(QPainter* painter, const QRectF& rect)
{
    // Keep dragged images outside the drawing area hidden; this is a preview overlay only.
    QPainterPath outside, canvas;
    outside.addRect(rect);
    canvas.addRect(scene.sceneRect());
    painter->fillPath(outside.subtracted(canvas), palette().brush(QPalette::Mid));
    QPen border(palette().dark().color(), 1);
    border.setCosmetic(true);
    painter->setPen(border);
    painter->setBrush(Qt::NoBrush);
    painter->drawRect(scene.sceneRect());
    if (highlight > 0) {
        QColor ink("#9D6AFF");
        ink.setAlphaF(highlight);
        QPen pulse(ink, 5);
        pulse.setCosmetic(true);
        painter->setPen(pulse);
        painter->drawRect(scene.sceneRect());
    }
}
void CanvasView::highlightResult()
{
    UiMotion::instance().animate(viewport(), .62, 0, 150, [this](qreal opacity) {
        highlight = opacity;
        viewport()->update();
    });
}
void CanvasView::setImage(const QImage& image)
{
    original = image;
    scene.clear();
    item = nullptr;
    if (image.isNull()) return;
    item = scene.addPixmap(QPixmap::fromImage(image));
    item->setFlag(QGraphicsItem::ItemIsMovable, editable);
    resetComposition();
}
void CanvasView::resetComposition()
{
    if (!item) return;
    const QRectF bounds = scene.sceneRect();
    const qreal scale = std::min(bounds.width() / original.width(), bounds.height() / original.height());
    item->setScale(scale);
    item->setPos(bounds.center() - QPointF(original.width(), original.height()) * (scale / 2));
    fitInView(bounds.adjusted(-7, -7, 7, 7), Qt::KeepAspectRatio);
    if (editable) emit compositionChanged();
}
QImage CanvasView::composition() const
{
    constexpr int renderScale = 4;
    QImage canvas(scene.sceneRect().size().toSize() * renderScale, QImage::Format_RGB32);
    canvas.fill(Qt::white);
    if (item) {
        QPainter painter(&canvas);
        painter.setRenderHint(QPainter::SmoothPixmapTransform);
        painter.scale(renderScale, renderScale);
        painter.setTransform(item->sceneTransform(), true);
        painter.drawImage(QPointF(0, 0), original);
    }
    return canvas;
}
void CanvasView::resizeEvent(QResizeEvent* event)
{
    QGraphicsView::resizeEvent(event);
    fitInView(scene.sceneRect().adjusted(-7, -7, 7, 7), Qt::KeepAspectRatio);
}
void CanvasView::wheelEvent(QWheelEvent* event)
{
    if (!editable || !item) { event->ignore(); return; }
    const QPointF before = item->mapFromScene(mapToScene(event->position().toPoint()));
    const double scale = std::clamp(item->scale() * (event->angleDelta().y() > 0 ? 1.1 : 1 / 1.1),
                                   .001, 100.);
    item->setScale(scale);
    const QPointF after = item->mapToScene(before);
    item->setPos(item->pos() + mapToScene(event->position().toPoint()) - after);
    emit compositionChanged();
    event->accept();
}
void CanvasView::mouseReleaseEvent(QMouseEvent* event)
{
    QGraphicsView::mouseReleaseEvent(event);
    if (editable && item) emit compositionChanged();
}
