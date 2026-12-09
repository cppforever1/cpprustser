#include "cpp_rs_serde.h"

struct TestStruct {};
class TestClass {};
enum class TestEnum {};
namespace test_namespace { struct Nested {}; }

static_assert(cpp_rs::schema_type_name<TestStruct>() == "TestStruct");
static_assert(cpp_rs::schema_type_name<TestClass>() == "TestClass");
static_assert(cpp_rs::schema_type_name<TestEnum>() == "TestEnum");
static_assert(cpp_rs::schema_type_name<test_namespace::Nested>() == "test_namespace::Nested");

int main() {}
