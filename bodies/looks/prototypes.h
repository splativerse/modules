#pragma once
#include <plantae/morphology.h>
#include <QJsonArray>
#include <QJsonObject>
#include <map>

namespace looks {
struct Model { QString name; int variant; double height, radius; QString detail{}; };

Model stock(botanist::Form form,double heightM,const std::string& lineage);
QString modelName(const std::string& lineage);

// Serialize each distinct provider geometry once per scene.
struct Prototypes {
    QJsonArray declarations;
    QJsonObject files;
    QString bindings;
    std::optional<Model> select(const botanist::Entity&);
    Model add(const plantae::Prototype&, const std::string& modelKey);
private:
    std::map<std::pair<std::string,unsigned>,Model> cache;
};
}
