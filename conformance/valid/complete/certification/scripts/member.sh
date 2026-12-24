#!/bin/sh
id -nG "$PARAM_USER" | grep -qw "$PARAM_GROUP"
