#pragma once
#include "looks.h"

namespace looks {
int surfaceWorker(const QString& resource);
void attachStream(const QJsonArray& catalogue, const QJsonObject& body, double seconds, bool solid, bool pieces, bool detail, bool spectrum,
                  Scene& scene, QJsonObject& files, QJsonObject& report);
}
