#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace demo::model {

using UserId = std::uint64_t;

enum class Access : std::uint8_t {
    Guest = 1,
    Member = 2,
    Admin = 4
};

struct Entity {
    UserId id;
};

class User final : public Entity {
public:
    struct Address {
        std::string city;
        std::array<char, 8> postal_code;
    };

    enum class State {
        Active,
        Suspended
    };

    std::string name;
    Access access;
    Address address;
    State state;
    std::vector<int> scores;
    std::optional<std::string> nickname;
    const Entity *manager;
    int (&matrix)[2][3];
    unsigned flags : 3;
};

} // namespace demo::model