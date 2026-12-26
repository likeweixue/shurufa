cmake_minimum_required(VERSION 3.22)
project(shurufa_jni C)

add_library(shurufa_jni SHARED shurufa_jni.c)

find_library(ANDROID_LOG_LIB log)
target_link_libraries(shurufa_jni ${ANDROID_LOG_LIB})

set(CORE_HEADER "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../../crates/core/include")
set(CORE_SO "${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libshurufa_core.so")
target_include_directories(shurufa_jni PRIVATE "${CORE_HEADER}")

if(EXISTS "${CORE_SO}")
    add_library(shurufa_core SHARED IMPORTED)
    set_target_properties(shurufa_core PROPERTIES IMPORTED_LOCATION "${CORE_SO}")
    target_link_libraries(shurufa_jni shurufa_core)
else()
    message(WARNING "未找到 ${CORE_SO}，请先构建 Rust 核心并放入 jniLibs/${ANDROID_ABI}/")
endif()
