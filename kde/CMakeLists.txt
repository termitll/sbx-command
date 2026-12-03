# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll

cmake_minimum_required(VERSION 3.20)
project(sbx-command-kde VERSION 0.6.1 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Widgets)
find_package(PkgConfig REQUIRED)
pkg_check_modules(ALSA REQUIRED IMPORTED_TARGET alsa)
find_package(Threads REQUIRED)

set(SBX_CORE_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../app/target/release/libsbx_core.a"
    CACHE FILEPATH "Path to Rust libsbx_core.a static library")

if(NOT EXISTS "${SBX_CORE_LIB}")
    message(FATAL_ERROR "Missing Rust core library at ${SBX_CORE_LIB}. Build with: cargo build --manifest-path app/Cargo.toml --no-default-features --features kde-ffi --release")
endif()

add_executable(sbx-command-kde
    src/main.cpp
    src/core_bridge.cpp
    src/eq_curve_widget.cpp
    src/main_window.cpp
)

target_include_directories(sbx-command-kde PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")

target_link_libraries(sbx-command-kde PRIVATE
    Qt6::Widgets
    "${SBX_CORE_LIB}"
    PkgConfig::ALSA
    Threads::Threads
    ${CMAKE_DL_LIBS}
    m
)
