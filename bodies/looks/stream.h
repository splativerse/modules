#pragma once
#include "looks.h"

namespace looks {
int surfaceWorker(const QString& resource);
struct StreamFeatures {
    bool solid=false, pieces=false, detail=false, spectrum=false, aggregate=false, finish=false;
};
void attachStream(const QJsonArray& catalogue, const QJsonObject& body, double seconds, StreamFeatures features,
                  Scene& scene, QJsonObject& files, QJsonObject& report);
}
