#!/bin/python3

from cli.test_base import TestBase
from cli.test_helpers import init_debian

class ExecTestBase(TestBase):
  """
  Base class for execute tests. Initializes a debian root for container access.
  """

  def setUp(self):
    super().setUp()
    init_debian(self.file_image)

  def tearDown(self):
    super().tearDown()