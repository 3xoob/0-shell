#!/bin/sh
echo "Enter directory name"
read dirname
if [ -d "$dirname" ]; then
  echo "Directory exist"
else
  mkdir "$dirname"
  echo "Directory created"
fi
