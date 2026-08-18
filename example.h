#include <string>
#include <vector>

enum class Role {
    Admin = 0,
    User = 1,
    Guest = 2
};

struct Person {
    int id;
    std::string name;
    bool active;
    Role role;
};

struct Company {
    std::string name;
    std::vector<Person> employees;
};
